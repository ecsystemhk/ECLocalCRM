pub mod api;
pub mod config;
pub mod custom_extensions;
pub mod db;
pub mod docx_engine;
pub mod error;
pub mod models;
pub mod numbering;
pub mod pdf_engine;
pub mod repositories;

#[cfg(test)]
mod tests {
    use super::config::{AppEnvironment, EnvironmentConfig};
    use super::db::connect_and_migrate;
    use super::models::*;
    use super::numbering::NumberingPatternEngine;
    use super::repositories::*;
    use chrono::NaiveDate;
    use rust_decimal_macros::dec;
    use std::time::Duration;

    async fn setup_test_dal() -> SqliteDal {
        let base_dir = std::env::temp_dir().join(format!("ec_local_crm_test_{}", uuid::Uuid::new_v4()));
        let cfg = EnvironmentConfig::resolve(AppEnvironment::TestMemory, &base_dir);
        let pool = connect_and_migrate(&cfg).await.expect("connect_and_migrate");
        SqliteDal::new(pool, cfg)
    }

    #[tokio::test]
    async fn test_16_tables_and_system_status() {
        let dal = setup_test_dal().await;
        let status = dal.system_status().await.expect("system_status");
        assert!(status.ok);
        assert!(status.foreign_keys_enabled);
        assert!(status.table_count >= 20, "Expected at least 20 schema tables, found: {:?}", status.tables);
        assert_eq!(status.backend_version, "V1.0.10");
        assert_eq!(status.sql_revision, "REV006");
        assert!(status.quote_preview.starts_with("Q#"));
        assert!(status.invoice_preview.starts_with("INV#"));
        assert!(status.receipt_preview.starts_with("REC#"));
    }

    #[tokio::test]
    async fn test_client_crud_customer_no_and_visibility_filter() {
        let dal = setup_test_dal().await;

        let c1 = dal
            .create_client(
                CreateClientInput {
                    customer_no: Some("001".to_string()),
                    company_name: "Acme Hong Kong Limited".to_string(),
                    contact_person: Some("Chan Tai Man".to_string()),
                    email: Some("info@acme.example.com".to_string()),
                    phone: Some("21234567".to_string()),
                    billing_address: Some("Central, HK".to_string()),
                    is_visible: Some(true),
                    status: Some("Active".to_string()),
                    notes: None,
                    projects: None,
                    case_pattern: None,
                    payment_term: None,
                    external_source: Some("asana".to_string()),
                    external_id: Some("proj_101".to_string()),
                },
                ActorSource::Cli,
            )
            .await
            .expect("create client 001");

        assert_eq!(c1.customer_no.as_deref(), Some("001"));

        // Duplicate customer_no should return ERR_DUPLICATE_CUSTOMER_NO
        let dup_err = dal
            .create_client(
                CreateClientInput {
                    customer_no: Some("001".to_string()),
                    company_name: "Duplicate Co".to_string(),
                    contact_person: None,
                    email: None,
                    phone: None,
                    billing_address: None,
                    is_visible: Some(true),
                    status: None,
                    notes: None,
                    projects: None,
                    case_pattern: None,
                    payment_term: None,
                    external_source: None,
                    external_id: None,
                },
                ActorSource::Cli,
            )
            .await
            .unwrap_err();
        assert_eq!(dup_err.error_code(), "ERR_DUPLICATE_CUSTOMER_NO");

        // Create archived/invisible prospect (Visible != Y)
        dal.create_client(
            CreateClientInput {
                customer_no: None,
                company_name: "Dormant Prospect Ltd".to_string(),
                contact_person: None,
                email: None,
                phone: None,
                billing_address: None,
                is_visible: Some(false),
                status: Some("Declined".to_string()),
                notes: None,
                projects: None,
                case_pattern: None,
                payment_term: None,
                external_source: None,
                external_id: None,
            },
            ActorSource::Gui,
        )
        .await
        .expect("create hidden client");

        let active_list = dal
            .list_clients(ClientFilter {
                only_visible: Some(true),
                status: None,
                search: None,
            })
            .await
            .unwrap();
        assert_eq!(active_list.len(), 1);

        let all_list = dal.list_clients(ClientFilter::default()).await.unwrap();
        assert_eq!(all_list.len(), 2);
    }

    #[tokio::test]
    async fn test_numbering_pattern_engine_reset_policies() {
        let dal = setup_test_dal().await;
        let d2026_jan = NaiveDate::from_ymd_opt(2026, 1, 15).unwrap();
        let d2026_feb = NaiveDate::from_ymd_opt(2026, 2, 10).unwrap();
        let d2027_jan = NaiveDate::from_ymd_opt(2027, 1, 5).unwrap();

        // Yearly policy
        let n1 = NumberingPatternEngine::allocate_next(
            &dal.pool,
            "Invoice",
            "INV#YYYY-XXXX",
            "Yearly",
            d2026_jan,
        )
        .await
        .unwrap();
        let n2 = NumberingPatternEngine::allocate_next(
            &dal.pool,
            "Invoice",
            "INV#YYYY-XXXX",
            "Yearly",
            d2026_feb,
        )
        .await
        .unwrap();
        let n3 = NumberingPatternEngine::allocate_next(
            &dal.pool,
            "Invoice",
            "INV#YYYY-XXXX",
            "Yearly",
            d2027_jan,
        )
        .await
        .unwrap();

        assert_eq!(n1, "INV#2026-0001");
        assert_eq!(n2, "INV#2026-0002");
        assert_eq!(n3, "INV#2027-0001");

        // Monthly policy
        let m1 = NumberingPatternEngine::allocate_next(
            &dal.pool,
            "Receipt",
            "REC#YYYYMM-XXX",
            "Monthly",
            d2026_jan,
        )
        .await
        .unwrap();
        let m2 = NumberingPatternEngine::allocate_next(
            &dal.pool,
            "Receipt",
            "REC#YYYYMM-XXX",
            "Monthly",
            d2026_feb,
        )
        .await
        .unwrap();
        assert_eq!(m1, "REC#202601-001");
        assert_eq!(m2, "REC#202602-001");
    }

    #[tokio::test]
    async fn test_decimal_precision_and_document_revision_lineage() {
        let dal = setup_test_dal().await;
        let client = dal
            .create_client(
                CreateClientInput {
                    customer_no: Some("029".to_string()),
                    company_name: "Precision Finance HK".to_string(),
                    contact_person: None,
                    email: None,
                    phone: None,
                    billing_address: None,
                    is_visible: Some(true),
                    status: None,
                    notes: None,
                    projects: None,
                    case_pattern: None,
                    payment_term: None,
                    external_source: None,
                    external_id: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        let quote = dal
            .create_document(
                CreateDocumentInput {
                    client_id: client.id,
                    doc_type: "Quotation".to_string(),
                    custom_doc_number: Some("2019_002".to_string()),
                    reference: Some("Project Alpha".to_string()),
                    issue_date: "2026-03-01".to_string(),
                    due_date: Some("2026-03-31".to_string()),
                    currency: Some("USD".to_string()),
                    discount_amount: Some(dec!(500.00)),
                    terms_conditions: None,
                    notes: None,
                    appendix_title: None,
                    appendix_image_data: None,
                    hide_qty_price: false,
                    target_completion_date: None,
                    is_locked: false,
                    items: vec![
                        DocumentItemInput {
                            item_code: None,
                            description: "System Architecture & Dev".to_string(),
                            quantity: dec!(3.50),
                            unit: "days".to_string(),
                            unit_price: dec!(4500.00),
                            discount_rate: dec!(0.00),
                        },
                        DocumentItemInput {
                            item_code: None,
                            description: "Cloud Setup".to_string(),
                            quantity: dec!(1.00),
                            unit: "lot".to_string(),
                            unit_price: dec!(2000.00),
                            discount_rate: dec!(10.00), // 1800.00
                        },
                    ],
                    ..Default::default()
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        // 3.5 * 4500 = 15750.00; 1 * 2000 * 0.9 = 1800.00 -> subtotal = 17550.00, total = 17050.00
        assert_eq!(quote.subtotal, dec!(17550.00));
        assert_eq!(quote.total_amount, dec!(17050.00));
        assert_eq!(quote.base_number, "2019_002");
        assert_eq!(quote.variant_tag, "");
        assert!(quote.is_latest_revision);

        // Create Revision 'a' -> 2019_002a
        let rev_a = dal
            .create_revision(quote.id, None, None, ActorSource::Gui)
            .await
            .unwrap();
        assert_eq!(rev_a.doc_number, "2019_002a");
        assert_eq!(rev_a.base_number, "2019_002");
        assert_eq!(rev_a.variant_tag, "a");
        assert!(rev_a.is_latest_revision);

        // Create Revision 'b' -> 2019_002b
        let rev_b = dal
            .create_revision(rev_a.id, None, None, ActorSource::Gui)
            .await
            .unwrap();
        assert_eq!(rev_b.doc_number, "2019_002b");

        let lineage = dal.get_revision_lineage("2019_002").await.unwrap();
        assert_eq!(lineage.len(), 3);
        assert_eq!(lineage[0].status, "Superseded");
        assert!(!lineage[0].is_latest_revision);
        assert_eq!(lineage[1].status, "Superseded");
        assert!(!lineage[1].is_latest_revision);
        assert!(lineage[2].is_latest_revision);
    }

    #[tokio::test]
    async fn test_two_step_attachment_staging_and_orphan_gc() {
        let dal = setup_test_dal().await;
        let client = dal
            .create_client(
                CreateClientInput {
                    customer_no: Some("005".to_string()),
                    company_name: "Vault Test Ltd".to_string(),
                    contact_person: None,
                    email: None,
                    phone: None,
                    billing_address: None,
                    is_visible: Some(true),
                    status: None,
                    notes: None,
                    projects: None,
                    case_pattern: None,
                    payment_term: None,
                    external_source: None,
                    external_id: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        // 1. Stage a file and cancel it -> should leave 0 attachments
        let staged_cancel = dal
            .stage_attachment("draft_nda.pdf", b"TEMP_NDA_CONTENT")
            .await
            .unwrap();
        assert!(std::path::Path::new(&staged_cancel.staging_path).exists());
        dal.cancel_staged_attachment(&staged_cancel.staging_token)
            .await
            .unwrap();
        assert!(!std::path::Path::new(&staged_cancel.staging_path).exists());

        // 2. Stage a file and commit it -> promoted to permanent client vault
        let staged_commit = dal
            .stage_attachment("signed_sla_2026.pdf", b"OFFICIAL_SLA_CONTENT_12345")
            .await
            .unwrap();
        let committed = dal
            .commit_attachment(
                client.id,
                &staged_commit.staging_token,
                "SLA",
                Some("SLA".to_string()),
                Some("Signed 2026 SLA".to_string()),
                ActorSource::Gui,
            )
            .await
            .unwrap();

        assert!(!std::path::Path::new(&staged_commit.staging_path).exists());
        assert!(std::path::Path::new(&committed.file_path).exists());
        assert_eq!(committed.category, "SLA");

        // 3. Stage an orphan file and run GC sweep with Duration::ZERO
        let _orphan = dal
            .stage_attachment("orphan.pdf", b"ORPHAN")
            .await
            .unwrap();
        let purged = dal.purge_expired_staging(Duration::ZERO).await.unwrap();
        assert_eq!(purged, 1);
    }

    #[tokio::test]
    async fn test_fifo_multi_package_manday_rollover_overage_and_dry_run() {
        let dal = setup_test_dal().await;
        let client = dal
            .create_client(
                CreateClientInput {
                    customer_no: Some("010".to_string()),
                    company_name: "Retainer Client HK".to_string(),
                    contact_person: None,
                    email: None,
                    phone: None,
                    billing_address: None,
                    is_visible: Some(true),
                    status: None,
                    notes: None,
                    projects: None,
                    case_pattern: None,
                    payment_term: None,
                    external_source: None,
                    external_id: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        // Package 1: 1.0 man-day
        let pkg1 = dal
            .create_package(
                CreateMandayPackageInput {
                    client_id: client.id,
                    package_name: "2025 Carryover Package (1 Day)".to_string(),
                    project_name: None,
                    invoice_id: None,
                    purchased_days: dec!(1.00),
                    unit_rate: dec!(4500.00),
                    purchase_date: "2025-12-01".to_string(),
                    expiry_date: None,
                    notes: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        // Package 2: 5.0 man-days
        let pkg2 = dal
            .create_package(
                CreateMandayPackageInput {
                    client_id: client.id,
                    package_name: "2026 Annual Package (5 Days)".to_string(),
                    project_name: None,
                    invoice_id: None,
                    purchased_days: dec!(5.00),
                    unit_rate: dec!(4500.00),
                    purchase_date: "2026-01-01".to_string(),
                    expiry_date: None,
                    notes: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        // 1. Dry-run deduction of 2.5 days -> should preview 1.0 from pkg1 + 1.5 from pkg2 without mutating DB
        let dry = dal
            .deduct_task(
                DeductMandayInput {
                    client_id: client.id,
                    package_id: None,
                    project_name: None,
                    task_date: "2026-02-10".to_string(),
                    task_title: "Payment Gateway Upgrade".to_string(),
                    task_description: None,
                    performed_by: Some("Eric".to_string()),
                    days_spent: dec!(2.50),
                    reference_no: Some("TASK-101".to_string()),
                    allow_overage: false,
                    dry_run: true,
                    external_source: None,
                    external_id: None,
                    hide_qty_price: false,
                },
                ActorSource::Cli,
            )
            .await
            .unwrap();

        assert!(dry.dry_run);
        assert_eq!(dry.balance_before, dec!(6.00));
        assert_eq!(dry.balance_after, dec!(3.50));
        assert_eq!(dry.slices.len(), 2);
        assert_eq!(dry.slices[0].package_id, Some(pkg1.id));
        assert_eq!(dry.slices[0].deducted_days, dec!(1.00));
        assert_eq!(dry.slices[1].package_id, Some(pkg2.id));
        assert_eq!(dry.slices[1].deducted_days, dec!(1.50));

        // Verify DB still has 6.00 days after dry_run
        let sum_after_dry = dal.get_client_summary(client.id).await.unwrap();
        assert_eq!(sum_after_dry.remaining_balance, dec!(6.00));

        // 2. Commit actual deduction of 2.5 days
        let committed = dal
            .deduct_task(
                DeductMandayInput {
                    client_id: client.id,
                    package_id: None,
                    project_name: None,
                    task_date: "2026-02-10".to_string(),
                    task_title: "Payment Gateway Upgrade".to_string(),
                    task_description: None,
                    performed_by: Some("Eric".to_string()),
                    days_spent: dec!(2.50),
                    reference_no: Some("TASK-101".to_string()),
                    allow_overage: false,
                    dry_run: false,
                    external_source: Some("asana".to_string()),
                    external_id: Some("task_999".to_string()),
                    hide_qty_price: false,
                },
                ActorSource::Cli,
            )
            .await
            .unwrap();

        assert_eq!(committed.balance_after, dec!(3.50));

        let summary = dal.get_client_summary(client.id).await.unwrap();
        assert_eq!(summary.remaining_balance, dec!(3.50));
        assert_eq!(summary.packages[0].status, "Depleted");
        assert_eq!(summary.packages[0].remaining_days, dec!(0.00));
        assert_eq!(summary.packages[1].status, "Active");
        assert_eq!(summary.packages[1].remaining_days, dec!(3.50));

        // 3. Test Overage rejection when allow_overage = false, and success when allow_overage = true
        let over_err = dal
            .deduct_task(
                DeductMandayInput {
                    client_id: client.id,
                    package_id: None,
                    project_name: None,
                    task_date: "2026-03-01".to_string(),
                    task_title: "Emergency Migration".to_string(),
                    task_description: None,
                    performed_by: Some("Eric".to_string()),
                    days_spent: dec!(4.00),
                    reference_no: None,
                    allow_overage: false,
                    dry_run: false,
                    external_source: None,
                    external_id: None,
                    hide_qty_price: false,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap_err();
        assert_eq!(over_err.error_code(), "ERR_INSUFFICIENT_MANDAY_BALANCE");

        let over_ok = dal
            .deduct_task(
                DeductMandayInput {
                    client_id: client.id,
                    package_id: None,
                    project_name: None,
                    task_date: "2026-03-01".to_string(),
                    task_title: "Emergency Migration".to_string(),
                    task_description: None,
                    performed_by: Some("Eric".to_string()),
                    days_spent: dec!(4.00),
                    reference_no: None,
                    allow_overage: true,
                    dry_run: false,
                    external_source: None,
                    external_id: None,
                    hide_qty_price: false,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();
        assert_eq!(over_ok.balance_after, dec!(-0.50));
    }

    #[tokio::test]
    async fn test_phase2_template_seeding_and_placeholder_inspection() {
        let dal = setup_test_dal().await;
        let templates = dal.list_templates().await.expect("list_templates");
        assert_eq!(templates.len(), 6, "Expected 6 seeded templates (3 .dotx + 3 Starter TC .docx)");

        for tpl in &templates {
            assert!(
                std::path::Path::new(&tpl.file_path).exists(),
                "Template file should exist at {}",
                tpl.file_path
            );
            assert!(
                tpl.placeholders.contains(&"{{DocNumber}}".to_string()),
                "Template {} missing {{{{DocNumber}}}}, found: {:?}",
                tpl.file_name,
                tpl.placeholders
            );
            assert!(
                tpl.placeholders.contains(&"{{ClientName}}".to_string()),
                "Template {} missing {{{{ClientName}}}}",
                tpl.file_name
            );
            assert!(
                tpl.placeholders.contains(&"{{GrandTotal}}".to_string()),
                "Template {} missing {{{{GrandTotal}}}}",
                tpl.file_name
            );
            assert!(
                tpl.placeholders.contains(&"{{ItemDescription}}".to_string()),
                "Template {} missing {{{{ItemDescription}}}}",
                tpl.file_name
            );
        }

        let pdf_diag = super::pdf_engine::PdfConverterEngine::detect(&dal.config.vault_root);
        assert_eq!(pdf_diag.tiers.len(), 4);
        assert!(!pdf_diag.selected_tier_id.is_empty());
    }

    #[tokio::test]
    async fn test_phase2_docx_and_pdf_compilation_for_all_doc_types() {
        use std::io::Read;
        let dal = setup_test_dal().await;

        for (doc_type, prefix) in [
            ("Invoice", "INV#"),
            ("Quotation", "Q#"),
            ("Receipt", "REC#"),
        ] {
            let compiled = dal
                .test_generate_sample_document(doc_type, ActorSource::Cli)
                .await
                .unwrap_or_else(|e| panic!("Failed to compile {}: {}", doc_type, e));

            assert!(compiled.ok);
            assert_eq!(compiled.doc_type, doc_type);
            assert!(
                compiled.doc_number.starts_with(prefix),
                "Expected doc_number to start with {}, got {}",
                prefix,
                compiled.doc_number
            );
            assert!(compiled.docx_size_bytes > 5_000);
            assert!(compiled.pdf_size_bytes > 500);

            // Inspect compiled .docx XML to verify tag replacement & dynamic multi-row expansion
            let docx_file = std::fs::File::open(&compiled.docx_path).expect("open compiled docx");
            let mut archive = zip::ZipArchive::new(docx_file).expect("read docx zip");

            let mut content_types_xml = String::new();
            archive
                .by_name("[Content_Types].xml")
                .expect("[Content_Types].xml")
                .read_to_string(&mut content_types_xml)
                .unwrap();
            assert!(
                content_types_xml.contains(
                    "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"
                ),
                ".dotx content type must be converted to .docx main+xml"
            );

            let mut doc_xml = String::new();
            archive
                .by_name("word/document.xml")
                .expect("word/document.xml")
                .read_to_string(&mut doc_xml)
                .unwrap();

            assert!(
                !doc_xml.contains("{{DocNumber}}"),
                "Unreplaced {{{{DocNumber}}}} in {}",
                doc_type
            );
            let expected_doc_no = compiled.doc_number.as_str();
            assert!(
                doc_xml.contains(expected_doc_no),
                "Compiled document.xml should contain allocated doc_number {}",
                expected_doc_no
            );
            assert!(
                doc_xml.contains("Sample Enterprise Holdings Ltd"),
                "Compiled document.xml should contain ClientName"
            );
            assert!(
                doc_xml.contains("Annual System Maintenance &amp; Cloud SLA Support (2026)"),
                "Compiled document.xml should contain XML-escaped item 1"
            );
            assert!(
                doc_xml.contains("Prepaid Man-Day Service Package (5 Man-Days)"),
                "Compiled document.xml should contain expanded item 2"
            );
            assert!(
                doc_xml.contains("40,000.00") || doc_xml.contains("40000.00"),
                "Compiled document.xml should contain GrandTotal 40,000.00"
            );

            // Inspect compiled .pdf header
            let pdf_bytes = std::fs::read(&compiled.pdf_path).expect("read compiled pdf");
            assert!(
                pdf_bytes.starts_with(b"%PDF-1."),
                "Compiled PDF should start with %PDF-1. header"
            );
        }
    }

    #[tokio::test]
    async fn test_phase2_all_four_pdf_converter_tiers() {
        use super::pdf_engine::PdfConverterEngine;
        let dal = setup_test_dal().await;

        let client = dal
            .create_client(
                CreateClientInput {
                    customer_no: Some("001".to_string()),
                    company_name: "Sample Enterprise Holdings Ltd".to_string(),
                    contact_person: Some("Alex Chan".to_string()),
                    email: Some("billing@sample-enterprise.example.com".to_string()),
                    phone: Some("+852 2000 0100".to_string()),
                    billing_address: Some("Suite 2401, 100 Example Avenue, Central".to_string()),
                    is_visible: Some(true),
                    status: Some("Active".to_string()),
                    notes: None,
                    projects: None,
                    case_pattern: None,
                    payment_term: None,
                    external_source: None,
                    external_id: None,
                },
                ActorSource::Cli,
            )
            .await
            .unwrap();
        let created_doc = dal
            .create_document(
                CreateDocumentInput {
                    client_id: client.id,
                    doc_type: "Invoice".to_string(),
                    custom_doc_number: None,
                    reference: Some("REF-2026-SLA".to_string()),
                    issue_date: "2026-11-15".to_string(),
                    due_date: Some("2026-12-15".to_string()),
                    currency: Some("USD".to_string()),
                    discount_amount: Some(dec!(0)),
                    terms_conditions: Some("Payment due within 30 days.".to_string()),
                    notes: None,
                    items: vec![DocumentItemInput {
                        item_code: None,
                        description: "System Maintenance & Support".to_string(),
                        quantity: dec!(1),
                        unit: "yr".to_string(),
                        unit_price: dec!(18000),
                        discount_rate: dec!(0),
                    }],
                    appendix_title: None,
                    appendix_image_data: None,
                    hide_qty_price: false,
                    target_completion_date: None,
                    is_locked: false,
                    ..Default::default()
                },
                ActorSource::Cli,
            )
            .await
            .unwrap();
        let compiled = dal
            .compile_document_files(created_doc.id, None, ActorSource::Cli)
            .await
            .expect("generate invoice for 4-tier test");
        let doc = &created_doc;
        let company = dal.get_company_profile().await.unwrap();

        let docx_path = std::path::PathBuf::from(&compiled.docx_path);
        let out_dir = docx_path.parent().unwrap();

        // Tier 1: Microsoft Word COM Automation (if WINWORD.EXE is installed on host)
        let diag = PdfConverterEngine::detect(&dal.config.vault_root);
        let word_avail = diag.tiers.iter().any(|t| t.id == "ms_word_com" && t.available);
        if word_avail {
            let tier1_pdf = out_dir.join("tier1_word_com.pdf");
            let used = PdfConverterEngine::compile_to_pdf_with_tier(
                &dal.config.vault_root,
                &docx_path,
                &tier1_pdf,
                &company,
                &client,
                doc,
                Some("ms_word_com"),
            )
            .expect("Tier 1 Word COM compile");
            assert_eq!(used, "ms_word_com");
            let meta = std::fs::metadata(&tier1_pdf).expect("tier1 pdf exists");
            assert!(meta.len() > 50_000, "Real MS Word COM PDF should be >50KB, got {}", meta.len());
        }

        // Tier 2 & Tier 3: Headless LibreOffice CLI (`--headless --convert-to pdf --outdir ...`)
        let lo_status_before = PdfConverterEngine::get_portable_setup_status(&dal.config.vault_root);
        assert!(!lo_status_before.tier3_available);
        assert_eq!(lo_status_before.state, "idle");

        #[cfg(windows)]
        {
            // Long desktop vault paths must redirect LibreOffice Portable to a short MAX_PATH-safe tools dir
            let long_vault = std::path::Path::new(
                r"C:\Users\demo_user\Desktop\ECLocalCRM-v1.0.0-win64-portable (2)\data\vault",
            );
            let safe_tools = PdfConverterEngine::preferred_portable_tools_dir(long_vault);
            assert!(
                safe_tools.to_string_lossy().len() <= 72,
                "Expected short MAX_PATH-safe tools dir <= 72 chars, got: {}",
                safe_tools.display()
            );

            let lo_dir = dal
                .config
                .vault_root
                .join("tools")
                .join("LibreOfficePortable")
                .join("App")
                .join("libreoffice")
                .join("program");
            std::fs::create_dir_all(&lo_dir).unwrap();
            let soffice_shim = lo_dir.join("soffice.cmd");
            // Batch shim that accepts `-env:UserInstallation=...`, validates `--headless --convert-to pdf --outdir <dir> <docx>`, and writes a valid PDF header
            std::fs::write(
                &soffice_shim,
                "@echo off\r\n:find_headless\r\nif \"%~1\"==\"\" exit /b 1\r\nif \"%~1\"==\"--headless\" goto check_args\r\nshift\r\ngoto find_headless\r\n:check_args\r\nif \"%~2\"==\"--convert-to\" if \"%~3\"==\"pdf\" if \"%~4\"==\"--outdir\" (\r\n  for %%F in (\"%~6\") do echo %%PDF-1.4 LIBREOFFICE_HEADLESS_OK > \"%~5\\%%~nF.pdf\"\r\n  exit /b 0\r\n)\r\nexit /b 1\r\n",
            )
            .unwrap();

            let lo_status_after = PdfConverterEngine::get_portable_setup_status(&dal.config.vault_root);
            assert!(lo_status_after.tier3_available);
            assert_eq!(lo_status_after.state, "completed");
            assert_eq!(lo_status_after.progress_pct, 100);

            let diag_with_lo = PdfConverterEngine::detect(&dal.config.vault_root);
            assert!(
                diag_with_lo
                    .tiers
                    .iter()
                    .any(|t| t.id == "portable_libreoffice" && t.available),
                "Tier 3 portable_libreoffice should be detected as available"
            );

            let tier3_pdf = out_dir.join("tier3_portable_lo.pdf");
            let used3 = PdfConverterEngine::compile_to_pdf_with_tier(
                &dal.config.vault_root,
                &docx_path,
                &tier3_pdf,
                &company,
                &client,
                doc,
                Some("portable_libreoffice"),
            )
            .expect("Tier 3 Portable LibreOffice compile");
            assert_eq!(used3, "portable_libreoffice");
            let tier3_bytes = std::fs::read(&tier3_pdf).expect("read tier3 pdf");
            assert!(tier3_bytes.starts_with(b"%PDF-1.4"));
        }

        // Tier 4: Built-in WebView2 / Native PDF Fallback Engine
        let tier4_pdf = out_dir.join("tier4_builtin.pdf");
        let used4 = PdfConverterEngine::compile_to_pdf_with_tier(
            &dal.config.vault_root,
            &docx_path,
            &tier4_pdf,
            &company,
            &client,
            doc,
            Some("builtin_fallback"),
        )
        .expect("Tier 4 Built-in Fallback compile");
        assert_eq!(used4, "builtin_fallback");
        let tier4_bytes = std::fs::read(&tier4_pdf).expect("read tier4 pdf");
        assert!(tier4_bytes.starts_with(b"%PDF-1."));

        // Tier 4 Native PDF 1.4 CJK regression check (no '??????????' replacement)
        let mut cjk_client = client.clone();
        cjk_client.company_name = "示範企業控股有限公司 Sample Enterprise Holdings Ltd".to_string();
        let mut cjk_doc = doc.clone();
        if let Some(first) = cjk_doc.items.first_mut() {
            first.description = "2026 年度系統維護服務 (Annual System Maintenance)".to_string();
        }
        let cjk_native_pdf = out_dir.join("tier4_cjk_native.pdf");
        PdfConverterEngine::write_builtin_pdf(&cjk_native_pdf, &company, &cjk_client, &cjk_doc)
            .expect("Tier 4 native CJK PDF");
        let cjk_bytes = std::fs::read(&cjk_native_pdf).expect("read cjk native pdf");
        assert!(cjk_bytes.starts_with(b"%PDF-1.4"));
        assert!(cjk_bytes.windows(b"/UniCNS-UTF16-H".len()).any(|w| w == b"/UniCNS-UTF16-H"));
        assert!(cjk_bytes.windows(b"793A7BC4".len()).any(|w| w == b"793A7BC4"));
        assert!(!cjk_bytes.windows(b"??????????".len()).any(|w| w == b"??????????"));
    }

    #[tokio::test]
    async fn test_phase4_quotation_to_invoice_and_payment_receipt_lifecycle() {
        let dal = setup_test_dal().await;
        let client = dal
            .create_client(
                CreateClientInput {
                    customer_no: Some("029".to_string()),
                    company_name: "Precision Finance HK Ltd".to_string(),
                    contact_person: Some("Alice Tam".to_string()),
                    email: Some("ap@precision.example.com".to_string()),
                    phone: Some("28881234".to_string()),
                    billing_address: Some("Central, Hong Kong".to_string()),
                    is_visible: Some(true),
                    status: Some("Active".to_string()),
                    notes: None,
                    projects: None,
                    case_pattern: None,
                    payment_term: None,
                    external_source: None,
                    external_id: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        // Update client profile
        let updated = dal
            .update_client(
                client.id,
                UpdateClientInput {
                    customer_no: Some("029".to_string()),
                    company_name: "Precision Finance HK Limited".to_string(),
                    contact_person: Some("Alice Tam".to_string()),
                    email: Some("ap@precision.example.com".to_string()),
                    phone: Some("28881234".to_string()),
                    billing_address: Some("Central, Hong Kong".to_string()),
                    is_visible: true,
                    status: "Active".to_string(),
                    notes: Some("VIP Retainer".to_string()),
                    projects: None,
                    case_pattern: None,
                    payment_term: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();
        assert_eq!(updated.company_name, "Precision Finance HK Limited");

        // 1. Create Quotation -> Create Revision 'a'
        let quote = dal
            .create_document(
                CreateDocumentInput {
                    client_id: client.id,
                    doc_type: "Quotation".to_string(),
                    custom_doc_number: Some("2026_001".to_string()),
                    reference: Some("CRM Rollout".to_string()),
                    issue_date: "2026-11-16".to_string(),
                    due_date: None,
                    currency: Some("USD".to_string()),
                    discount_amount: Some(dec!(0.00)),
                    terms_conditions: None,
                    notes: None,
                    appendix_title: None,
                    appendix_image_data: None,
                    hide_qty_price: false,
                    target_completion_date: None,
                    is_locked: false,
                    items: vec![DocumentItemInput {
                        item_code: None,
                        description: "Enterprise CRM Setup".to_string(),
                        quantity: dec!(2.00),
                        unit: "days".to_string(),
                        unit_price: dec!(5000.00),
                        discount_rate: dec!(0.00),
                    }],
                    ..Default::default()
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        let rev_a = dal
            .create_revision(quote.id, None, None, ActorSource::Gui)
            .await
            .unwrap();
        assert_eq!(rev_a.doc_number, "2026_001a");

        // 2. Convert Revision 'a' to Invoice
        let invoice = dal
            .convert_quotation_to_invoice(rev_a.id, ActorSource::Gui)
            .await
            .unwrap();
        assert_eq!(invoice.doc_type, "Invoice");
        assert!(invoice.doc_number.starts_with("INV#"));
        assert_eq!(invoice.total_amount, dec!(10000.00));
        assert_eq!(invoice.parent_id, Some(rev_a.id));

        let quote_after = dal.get_document(rev_a.id).await.unwrap();
        assert_eq!(quote_after.status, "Accepted");

        // 3. Record Full Payment + Generate Official Receipt
        let pay_res = dal
            .record_payment(
                invoice.id,
                RecordPaymentInput {
                    payment_date: "2026-11-16".to_string(),
                    amount: dec!(10000.00),
                    bank_charge: Some(dec!(200.00)),
                    net_amount: Some(dec!(9800.00)),
                    payment_method: "bank_transfer".to_string(),
                    reference_no: Some("HSBC-TX-9912".to_string()),
                    generate_receipt: true,
                    notes: Some("Full settlement".to_string()),
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        assert_eq!(pay_res.invoice.status, "Paid");
        assert_eq!(pay_res.invoice.paid_amount, dec!(10000.00));
        assert_eq!(pay_res.payment.bank_charge, dec!(200.00));
        assert_eq!(pay_res.payment.net_amount, dec!(9800.00));
        let receipt = pay_res.receipt.expect("receipt generated");
        assert_eq!(receipt.doc_type, "Receipt");
        assert!(receipt.doc_number.starts_with("REC#"));
        assert_eq!(receipt.total_amount, dec!(10000.00));
        assert_eq!(pay_res.payment.receipt_doc_id, Some(receipt.id));
    }

    #[tokio::test]
    async fn test_phase5_recurring_ma_and_dashboard_summary() {
        let dal = setup_test_dal().await;
        let client = dal
            .create_client(
                CreateClientInput {
                    customer_no: Some("055".to_string()),
                    company_name: "Harbour Cloud Ltd".to_string(),
                    contact_person: Some("Chris Lam".to_string()),
                    email: Some("chris@harbour.example.com".to_string()),
                    phone: None,
                    billing_address: None,
                    is_visible: Some(true),
                    status: Some("Active".to_string()),
                    notes: None,
                    projects: None,
                    case_pattern: None,
                    payment_term: None,
                    external_source: None,
                    external_id: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        // Monthly, Yearly, 2-Year schedules
        let s_monthly = dal
            .create_schedule(
                CreateRecurringScheduleInput {
                    client_id: client.id,
                    title: "Monthly Azure Hosting & MA".to_string(),
                    frequency: "Monthly".to_string(),
                    billing_day: 15,
                    advance_notice_days: Some(7),
                    next_billing_date: "2026-11-15".to_string(),
                    next_bill_year: Some("2026".to_string()),
                    with_hosting: true,
                    hosting_provider: Some("Azure".to_string()),
                    hosting_cost: dec!(1200.00),
                    amount: dec!(4000.00),
                    year_amount: dec!(48000.00),
                    domain_url: Some("https://harbour.example.com".to_string()),
                    ssl_expiry_date: None,
                    domain_expiry_date: None,
                    external_source: None,
                    external_id: None,
                    status: None,
                    hide_qty_price: false,
                    project_name: None,
                    billing_month_offset: 0,
                    items: Some(vec![RecurringScheduleItemInput {
                        item_code: None,
                        description: "Azure VM & Support Retainer".to_string(),
                        quantity: dec!(1.00),
                        unit: "mo".to_string(),
                        unit_price: dec!(4000.00),
                    }]),
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();
        #[cfg(feature = "it-pack")]
        assert_eq!(s_monthly.net_margin, dec!(46800.00));
        #[cfg(not(feature = "it-pack"))]
        assert_eq!(s_monthly.net_margin, dec!(48000.00));

        let s_yearly = dal
            .create_schedule(
                CreateRecurringScheduleInput {
                    client_id: client.id,
                    title: "Annual Web Maintenance".to_string(),
                    frequency: "Yearly".to_string(),
                    billing_day: 10,
                    advance_notice_days: Some(14),
                    next_billing_date: "2026-11-10".to_string(),
                    next_bill_year: Some("2026".to_string()),
                    with_hosting: true,
                    hosting_provider: Some("WinHost".to_string()),
                    hosting_cost: dec!(1000.00),
                    amount: dec!(12000.00),
                    year_amount: dec!(12000.00),
                    domain_url: None,
                    ssl_expiry_date: None,
                    domain_expiry_date: None,
                    external_source: None,
                    external_id: None,
                    status: None,
                    hide_qty_price: false,
                    project_name: None,
                    billing_month_offset: 0,
                    items: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();
        #[cfg(feature = "it-pack")]
        assert_eq!(s_yearly.net_margin, dec!(11000.00));
        #[cfg(not(feature = "it-pack"))]
        assert_eq!(s_yearly.net_margin, dec!(12000.00));

        let s_two_yr = dal
            .create_schedule(
                CreateRecurringScheduleInput {
                    client_id: client.id,
                    title: "2-Year SSL & Domain Retainer".to_string(),
                    frequency: "2-Year".to_string(),
                    billing_day: 5,
                    advance_notice_days: Some(30),
                    next_billing_date: "2026-11-05".to_string(),
                    next_bill_year: Some("2026".to_string()),
                    with_hosting: false,
                    hosting_provider: None,
                    hosting_cost: dec!(0.00),
                    amount: dec!(4800.00),
                    year_amount: dec!(2400.00),
                    domain_url: None,
                    ssl_expiry_date: None,
                    domain_expiry_date: None,
                    external_source: None,
                    external_id: None,
                    status: None,
                    hide_qty_price: false,
                    project_name: None,
                    billing_month_offset: 0,
                    items: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        // Batch generate on 2026-11-16 -> all 3 due
        let batch1 = dal
            .batch_generate_due_invoices("2026-11-16", ActorSource::Gui)
            .await
            .unwrap();
        assert_eq!(batch1.generated_count, 3);
        assert_eq!(batch1.updated_schedules.len(), 3);
        assert!(
            batch1.invoices.iter().all(|inv| {
                inv.recurring_schedule_id.is_some()
                    && inv.notes.is_none()
                    && inv.terms_conditions.is_none()
            }),
            "Generated MA invoices must use structured recurring_schedule_id without boilerplate notes/terms"
        );

        let m_after = batch1
            .updated_schedules
            .iter()
            .find(|s| s.id == s_monthly.id)
            .unwrap();
        assert_eq!(m_after.next_billing_date, "2026-12-15");

        let y_after = batch1
            .updated_schedules
            .iter()
            .find(|s| s.id == s_yearly.id)
            .unwrap();
        assert_eq!(y_after.next_billing_date, "2027-11-10");

        let b_after = batch1
            .updated_schedules
            .iter()
            .find(|s| s.id == s_two_yr.id)
            .unwrap();
        assert_eq!(b_after.next_billing_date, "2028-11-05");

        // Idempotency: running batch generate again on 2026-11-16 generates 0
        let batch2 = dal
            .batch_generate_due_invoices("2026-11-16", ActorSource::Gui)
            .await
            .unwrap();
        assert_eq!(batch2.generated_count, 0);

        // Low man-day balance check + Dashboard summary
        dal.create_package(
            CreateMandayPackageInput {
                client_id: client.id,
                package_name: "Small Support Pack".to_string(),
                project_name: None,
                invoice_id: None,
                purchased_days: dec!(1.50),
                unit_rate: dec!(4000.00),
                purchase_date: "2026-11-01".to_string(),
                expiry_date: None,
                notes: None,
            },
            ActorSource::Gui,
        )
        .await
        .unwrap();

        let dash = dal.get_dashboard_summary("2026-11-16").await.unwrap();
        assert_eq!(dash.outstanding_ar, dec!(20800.00));
        assert_eq!(dash.mrr, dec!(5200.00)); // 4000 + 12000/12 + 4800/24 = 4000 + 1000 + 200
        assert_eq!(dash.ytd_invoiced, dec!(20800.00));
        assert_eq!(dash.due_schedules.len(), 0);
        assert_eq!(dash.upcoming_renewals.len(), 1); // 2026-12-15 is within 60 days
        assert_eq!(dash.low_manday_clients.len(), 1);
        assert_eq!(dash.cashflow_series.len(), 12);
    }

    #[tokio::test]
    async fn test_unbilled_ar_requires_target_completion_date_and_deducts_linked_invoices() {
        let dal = setup_test_dal().await;
        let client = dal
            .create_client(
                CreateClientInput {
                    customer_no: Some("029".to_string()),
                    company_name: "Backlog Client Ltd".to_string(),
                    contact_person: None,
                    email: None,
                    phone: None,
                    billing_address: None,
                    status: Some("Active".to_string()),
                    is_visible: Some(true),
                    notes: None,
                    projects: None,
                    case_pattern: None,
                    payment_term: None,
                    external_source: None,
                    external_id: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        // Historical/unscheduled Accepted quotation (no target_completion_date) -> excluded
        let q_unscheduled = dal
            .create_document(
                CreateDocumentInput {
                    client_id: client.id,
                    doc_type: "Quotation".to_string(),
                    custom_doc_number: None,
                    reference: Some("Legacy Project".to_string()),
                    issue_date: "2026-01-10".to_string(),
                    due_date: None,
                    currency: Some("USD".to_string()),
                    discount_amount: Some(dec!(0.00)),
                    terms_conditions: None,
                    notes: None,
                    appendix_title: None,
                    appendix_image_data: None,
                    hide_qty_price: false,
                    target_completion_date: None,
                    is_locked: false,
                    items: vec![DocumentItemInput {
                        item_code: None,
                        description: "Legacy Scope".to_string(),
                        quantity: dec!(1),
                        unit: "lot".to_string(),
                        unit_price: dec!(50000.00),
                        discount_rate: dec!(0.00),
                    }],
                    ..Default::default()
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();
        dal.update_document_metadata(
            q_unscheduled.id,
            UpdateDocumentMetadataInput {
                issue_date: q_unscheduled.issue_date.clone(),
                status: "Accepted".to_string(),
                total_amount: q_unscheduled.total_amount,
                notes: None,
                due_date: None,
                discount_amount: None,
                items: None,
                reference: None,
                appendix_title: None,
                appendix_image_data: None,
                clear_appendix: None,
                hide_qty_price: None,
                target_completion_date: None,
                is_locked: None,
                ..Default::default()
            },
            ActorSource::Gui,
        )
        .await
        .unwrap();

        // Scheduled Accepted quotation (with target_completion_date) -> included
        let q_scheduled = dal
            .create_document(
                CreateDocumentInput {
                    client_id: client.id,
                    doc_type: "Quotation".to_string(),
                    custom_doc_number: None,
                    reference: Some("Active Enhancement".to_string()),
                    issue_date: "2026-10-01".to_string(),
                    due_date: None,
                    currency: Some("USD".to_string()),
                    discount_amount: Some(dec!(0.00)),
                    terms_conditions: None,
                    notes: None,
                    appendix_title: None,
                    appendix_image_data: None,
                    hide_qty_price: false,
                    target_completion_date: Some("2026-12-31".to_string()),
                    is_locked: false,
                    items: vec![DocumentItemInput {
                        item_code: None,
                        description: "Enhancement Milestones".to_string(),
                        quantity: dec!(1),
                        unit: "lot".to_string(),
                        unit_price: dec!(100000.00),
                        discount_rate: dec!(0.00),
                    }],
                    ..Default::default()
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();
        dal.update_document_metadata(
            q_scheduled.id,
            UpdateDocumentMetadataInput {
                issue_date: q_scheduled.issue_date.clone(),
                status: "Accepted".to_string(),
                total_amount: q_scheduled.total_amount,
                notes: None,
                due_date: None,
                discount_amount: None,
                items: None,
                reference: None,
                appendix_title: None,
                appendix_image_data: None,
                clear_appendix: None,
                hide_qty_price: None,
                target_completion_date: None,
                is_locked: None,
                ..Default::default()
            },
            ActorSource::Gui,
        )
        .await
        .unwrap();

        let dash_before = dal.get_dashboard_summary("2026-11-16").await.unwrap();
        assert_eq!(dash_before.unbilled_ar_items.len(), 1);
        assert_eq!(dash_before.unbilled_ar_items[0].reference, q_scheduled.doc_number);
        assert_eq!(dash_before.unbilled_ar_items[0].amount, dec!(100000.00));
        assert_eq!(
            dash_before.unbilled_ar_items[0].target_completion_date.as_deref(),
            Some("2026-12-31")
        );
        assert_eq!(dash_before.outstanding_ar, dec!(100000.00));

        // Convert to linked invoice (unpaid): unbilled backlog becomes 0, outstanding_ar stays 100,000 (no double counting)
        let _inv = dal
            .convert_quotation_to_invoice(q_scheduled.id, ActorSource::Gui)
            .await
            .unwrap();
        let dash_after = dal.get_dashboard_summary("2026-11-16").await.unwrap();
        assert_eq!(dash_after.unbilled_ar_items.len(), 0);
        assert_eq!(dash_after.outstanding_ar, dec!(100000.00));
    }

    #[tokio::test]
    async fn test_phase6_backups_templates_and_company_profile() {
        let dal = setup_test_dal().await;

        // 1. Rolling backup retention: create 9 snapshots with keep_last = 7 -> 7 retained
        for i in 0..9 {
            let snap = dal
                .create_backup(
                    "auto",
                    7,
                    if i % 2 == 0 {
                        ActorSource::Gui
                    } else {
                        ActorSource::Cli
                    },
                )
                .await
                .unwrap();
            assert!(std::path::Path::new(&snap.file_path).exists());
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        let backups = dal.list_backups().await.unwrap();
        assert_eq!(backups.len(), 7);

        // 2. Upload custom .dotx template & set default
        dal.ensure_default_templates().await.unwrap();
        let seeded = dal.list_templates().await.unwrap();
        let existing_bytes = std::fs::read(&seeded[0].file_path).unwrap();
        let b64 = crate::encode_test_base64(&existing_bytes);

        let uploaded = dal
            .upload_template(
                UploadTemplateInput {
                    template_name: "Custom Invoice 2026".to_string(),
                    doc_type: "Invoice".to_string(),
                    language: "en".to_string(),
                    file_name: "custom_invoice_2026.dotx".to_string(),
                    content_base64: b64,
                },
                ActorSource::Cli,
            )
            .await
            .unwrap();
        assert!(!uploaded.is_default);

        let defaulted = dal
            .set_default_template(uploaded.id, ActorSource::Gui)
            .await
            .unwrap();
        assert!(defaulted.is_default);

        // 3. Update Company Profile & Banking/FPS details
        let updated_profile = dal
            .update_company_profile(
                UpdateCompanyProfileInput {
                    company_name_en: "Acme Consulting Limited".to_string(),
                    company_name_tc: Some("亞美顧問有限公司".to_string()),
                    br_number: Some("BR-00000000".to_string()),
                    address_en: Some("Suite 100, 1 Example Way, Central".to_string()),
                    address_tc: Some("中環示例道1號100室".to_string()),
                    phone: Some("+852 2000 0000".to_string()),
                    email: Some("billing@acme.example.com".to_string()),
                    bank_name: Some("Example Bank".to_string()),
                    bank_account_no: Some("000-000000-001".to_string()),
                    bank_account_name: Some("Acme Consulting Limited".to_string()),
                    fps_id: Some("10000001".to_string()),
                    payment_instructions_en: Some("FPS or Bank Transfer".to_string()),
                    payment_instructions_tc: Some("FPS 或銀行轉賬".to_string()),
                    logo_path: None,
                    clear_logo: None,
                    ..Default::default()
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();
        assert_eq!(updated_profile.fps_id, "10000001");

        // 4. Verify Audit Logs recorded across GUI and CLI
        let logs = dal.list_logs(50).await.unwrap();
        assert!(logs.iter().any(|l| l.actor_source == "GUI"));
        assert!(logs.iter().any(|l| l.actor_source == "CLI"));
    }

    #[tokio::test]
    async fn test_support_cases_effort_and_message_editing() {
        let dal = setup_test_dal().await;
        let client = dal
            .create_client(
                CreateClientInput {
                    customer_no: Some("701".to_string()),
                    company_name: "Sample Tech Client Ltd".to_string(),
                    contact_person: Some("Alex".to_string()),
                    email: Some("alex@example.com".to_string()),
                    phone: None,
                    billing_address: None,
                    is_visible: Some(true),
                    status: Some("Active".to_string()),
                    notes: None,
                    projects: None,
                    case_pattern: None,
                    payment_term: None,
                    external_source: None,
                    external_id: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        let created = dal
            .create_support_case(
                CreateSupportCaseInput {
                    client_id: client.id,
                    project_name: None,
                    custom_case_number: None,
                    title: "CSV export UTF-8 BOM".to_string(),
                    category: Some("Bug".to_string()),
                    priority: Some("High".to_string()),
                    status: Some("Open".to_string()),
                    reported_by: Some("Alex".to_string()),
                    assigned_to: Some("Sam".to_string()),
                    is_chargeable: false,
                    estimated_days: Some(dec!(0.00)),
                    time_spent_hours: Some(dec!(1.20)),
                    opened_date: Some("2026-11-24".to_string()),
                    resolved_date: None,
                    initial_message: Some("Initial client report".to_string()),
                    initial_sender_role: Some("Client".to_string()),
                    initial_sender_name: Some("Alex".to_string()),
                    staged_file_ids: Vec::new(),
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        assert_eq!(created.case_info.time_spent_hours, dec!(1.20));
        assert_eq!(created.messages.len(), 1);

        let edited_msg = dal
            .update_case_message(
                created.messages[0].id,
                UpdateCaseMessageInput {
                    sender_role: "Client".to_string(),
                    sender_name: "Alex".to_string(),
                    body: "Updated client report with reproduction steps".to_string(),
                    staged_file_ids: Vec::new(),
                    delete_attachment_ids: Vec::new(),
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();
        assert_eq!(
            edited_msg.body,
            "Updated client report with reproduction steps"
        );

        let updated_case = dal
            .update_support_case(
                created.case_info.id,
                UpdateSupportCaseInput {
                    project_name: None,
                    title: created.case_info.title.clone(),
                    category: created.case_info.category.clone(),
                    priority: created.case_info.priority.clone(),
                    status: "Resolved".to_string(),
                    reported_by: created.case_info.reported_by.clone(),
                    assigned_to: created.case_info.assigned_to.clone(),
                    is_chargeable: false,
                    estimated_days: dec!(0.00),
                    time_spent_hours: Some(dec!(1.50)),
                    opened_date: created.case_info.opened_date.clone(),
                    resolved_date: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();
        assert_eq!(updated_case.case_info.time_spent_hours, dec!(1.50));
        assert!(updated_case.case_info.resolved_date.is_some());
    }

    #[tokio::test]
    async fn test_create_client_with_projects() {
        let dal = setup_test_dal().await;
        let projs = vec![
            ClientProjectEntry {
                name: "ERP Migration Phase 1".to_string(),
                status: "Proj: SA&D + Dev".to_string(),
                notes: Some("Kickoff in Q1".to_string()),
                owner_email: Some("pm@example.com".to_string()),
                owner_phone: Some("+852 9123 4567".to_string()),
            },
            ClientProjectEntry {
                name: "Annual Cloud Maintenance".to_string(),
                status: "Maintenance".to_string(),
                notes: None,
                owner_email: None,
                owner_phone: None,
            },
        ];

        let client = dal
            .create_client(
                CreateClientInput {
                    customer_no: Some("888".to_string()),
                    company_name: "Project Test Client Ltd".to_string(),
                    contact_person: Some("Ada Lovelace".to_string()),
                    email: Some("ada@example.com".to_string()),
                    phone: None,
                    billing_address: None,
                    is_visible: Some(true),
                    status: Some("Active".to_string()),
                    notes: None,
                    projects: Some(projs),
                    case_pattern: None,
                    payment_term: None,
                    external_source: None,
                    external_id: None,
                },
                ActorSource::Gui,
            )
            .await
            .expect("create client with projects");

        assert_eq!(client.projects.len(), 2);
        assert_eq!(client.projects[0].name, "ERP Migration Phase 1");
        assert_eq!(client.projects[0].status, "Proj: SA&D + Dev");
        assert_eq!(client.projects[0].owner_email.as_deref(), Some("pm@example.com"));
        assert_eq!(client.projects[1].name, "Annual Cloud Maintenance");
        assert_eq!(client.projects[1].status, "Maintenance");

        // Verify refetched client also contains the projects from database
        let fetched = dal.get_client(client.id).await.expect("get client");
        assert_eq!(fetched.projects.len(), 2);
        assert_eq!(fetched.projects[0].name, "ERP Migration Phase 1");
        assert_eq!(fetched.projects[1].status, "Maintenance");
    }

    #[tokio::test]
    async fn test_payment_terms_and_due_date_inheritance() {
        use crate::models::{
            compute_due_date_for_term, resolve_effective_payment_term, CreateRecurringScheduleInput,
        };
        use chrono::NaiveDate;

        // 1. Verify date calculation for all presets (including leap year EOM & Dec->Jan EOM_NEXT)
        let d_feb = NaiveDate::from_ymd_opt(2024, 2, 10).unwrap();
        assert_eq!(
            compute_due_date_for_term(d_feb, "DUE_ON_RECEIPT").to_string(),
            "2024-02-10"
        );
        assert_eq!(
            compute_due_date_for_term(d_feb, "NET_7").to_string(),
            "2024-02-17"
        );
        assert_eq!(
            compute_due_date_for_term(d_feb, "NET_14").to_string(),
            "2024-02-24"
        );
        assert_eq!(
            compute_due_date_for_term(d_feb, "NET_15").to_string(),
            "2024-02-25"
        );
        assert_eq!(
            compute_due_date_for_term(d_feb, "EOM").to_string(),
            "2024-02-29"
        );
        let d_dec = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
        assert_eq!(
            compute_due_date_for_term(d_dec, "EOM_NEXT").to_string(),
            "2027-01-31"
        );
        assert_eq!(
            compute_due_date_for_term(d_dec, "CUSTOM:90").to_string(),
            "2027-03-05"
        );
        assert_eq!(
            resolve_effective_payment_term(Some("SYSTEM_DEFAULT"), "NET_45", 30),
            "NET_45"
        );
        assert_eq!(
            resolve_effective_payment_term(Some("NET_15"), "NET_45", 30),
            "NET_15"
        );

        let dal = setup_test_dal().await;

        // 2. Set system default payment term to NET_45
        let prefs = dal
            .update_export_preferences(
                None,
                "legacy",
                None,
                None,
                None,
                None,
                Some("NET_45".to_string()),
                ActorSource::Gui,
            )
            .await
            .expect("update prefs");
        assert_eq!(prefs.default_payment_term, "NET_45");
        assert_eq!(prefs.default_payment_terms_days, 45);

        // Client inheriting system default
        let default_client = dal
            .create_client(
                CreateClientInput {
                    company_name: "System Default Term Client".to_string(),
                    ..Default::default()
                },
                ActorSource::Gui,
            )
            .await
            .expect("create default client");
        assert_eq!(default_client.payment_term, None);

        let inv_default = dal
            .create_document(
                CreateDocumentInput {
                    client_id: default_client.id,
                    doc_type: "Invoice".to_string(),
                    issue_date: "2026-11-01".to_string(),
                    due_date: None,
                    items: vec![DocumentItemInput {
                        item_code: None,
                        description: "Service".to_string(),
                        quantity: dec!(1),
                        unit: "lot".to_string(),
                        unit_price: dec!(1000),
                        discount_rate: dec!(0),
                    }],
                    ..Default::default()
                },
                ActorSource::Gui,
            )
            .await
            .expect("create invoice with system default");
        assert_eq!(inv_default.due_date.as_deref(), Some("2026-12-16"));

        // 3. Client with explicit EOM_NEXT payment term override
        let eom_client = dal
            .create_client(
                CreateClientInput {
                    company_name: "EOM Next Client Ltd".to_string(),
                    payment_term: Some("EOM_NEXT".to_string()),
                    ..Default::default()
                },
                ActorSource::Gui,
            )
            .await
            .expect("create eom client");
        assert_eq!(eom_client.payment_term.as_deref(), Some("EOM_NEXT"));

        // Direct invoice creation inherits EOM_NEXT
        let inv_eom = dal
            .create_document(
                CreateDocumentInput {
                    client_id: eom_client.id,
                    doc_type: "Invoice".to_string(),
                    issue_date: "2026-11-12".to_string(),
                    due_date: None,
                    items: vec![DocumentItemInput {
                        item_code: None,
                        description: "Monthly Retainer".to_string(),
                        quantity: dec!(1),
                        unit: "lot".to_string(),
                        unit_price: dec!(5000),
                        discount_rate: dec!(0),
                    }],
                    ..Default::default()
                },
                ActorSource::Gui,
            )
            .await
            .expect("create invoice with EOM_NEXT");
        assert_eq!(inv_eom.due_date.as_deref(), Some("2026-12-31"));

        // Recurring MA schedule invoice generation also uses client's EOM_NEXT
        let sched = dal
            .create_schedule(
                CreateRecurringScheduleInput {
                    client_id: eom_client.id,
                    title: "Cloud Hosting".to_string(),
                    frequency: "Monthly".to_string(),
                    billing_day: 1,
                    next_billing_date: "2026-11-15".to_string(),
                    amount: dec!(2000),
                    status: Some("Active".to_string()),
                    ..Default::default()
                },
                ActorSource::Gui,
            )
            .await
            .expect("create recurring schedule");
        let rec_inv = dal
            .generate_schedule_invoice(
                sched.id,
                Some("2026-11-15"),
                ActorSource::Gui,
            )
            .await
            .expect("generate recurring invoice");
        assert_eq!(rec_inv.invoice.due_date.as_deref(), Some("2026-12-31"));

        // Explicit due_date override is preserved
        let inv_manual = dal
            .create_document(
                CreateDocumentInput {
                    client_id: eom_client.id,
                    doc_type: "Invoice".to_string(),
                    issue_date: "2026-11-12".to_string(),
                    due_date: Some("2026-11-20".to_string()),
                    items: vec![DocumentItemInput {
                        item_code: None,
                        description: "Urgent".to_string(),
                        quantity: dec!(1),
                        unit: "lot".to_string(),
                        unit_price: dec!(500),
                        discount_rate: dec!(0),
                    }],
                    ..Default::default()
                },
                ActorSource::Gui,
            )
            .await
            .expect("create invoice with explicit due_date");
        assert_eq!(inv_manual.due_date.as_deref(), Some("2026-11-20"));
    }

    #[tokio::test]
    async fn test_other_income_fx_dashboard_and_client_credit_offset() {
        let dal = setup_test_dal().await;
        let client = dal
            .create_client(
                CreateClientInput {
                    company_name: "App Studio Client".to_string(),
                    ..Default::default()
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        // 1. General foreign-currency income (Google AdMob EUR -> USD)
        let admob = dal
            .create_other_income(
                CreateOtherIncomeInput {
                    income_date: "2026-11-20".to_string(),
                    channel: "Google AdMob".to_string(),
                    title: "Nov 2026 AdMob Payout".to_string(),
                    original_currency: "EUR".to_string(),
                    gross_amount: dec!(105.00),
                    platform_fee: dec!(5.00),
                    exchange_rate: Some(dec!(7.78)),
                    settlement_currency: Some("HKD".to_string()),
                    net_settled_amount: dec!(778.00),
                    reference_no: Some("ADM-202611".to_string()),
                    client_id: None,
                    project_name: None,
                    is_client_credit: false,
                    attachment_staging_token: None,
                    attachment_path: None,
                    notes: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();
        assert_eq!(admob.net_original_amount, dec!(100.00));
        assert_eq!(admob.net_settled_amount, dec!(778.00));
        assert!(!admob.is_client_credit);

        // 2. Client-linked Apple IAP revenue held as MA credit
        let credit = dal
            .create_other_income(
                CreateOtherIncomeInput {
                    income_date: "2026-11-25".to_string(),
                    channel: "Apple App Store (IAP)".to_string(),
                    title: "Client App IAP Nov 2026".to_string(),
                    original_currency: "EUR".to_string(),
                    gross_amount: dec!(100.00),
                    platform_fee: dec!(15.00),
                    exchange_rate: Some(dec!(7.80)),
                    settlement_currency: Some("HKD".to_string()),
                    net_settled_amount: dec!(663.00),
                    reference_no: Some("AAPL-202611".to_string()),
                    client_id: Some(client.id),
                    project_name: Some("Mobile App".to_string()),
                    is_client_credit: true,
                    attachment_staging_token: None,
                    attachment_path: None,
                    notes: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();
        assert!(credit.is_client_credit);
        assert_eq!(credit.applied_invoice_id, None);

        // Dashboard should include both other_income entries in fy_collected / ytd_collected
        let dash = dal.get_dashboard_summary("2026-11-28").await.unwrap();
        assert_eq!(dash.ytd_collected, dec!(1441.00));
        assert_eq!(dash.fy_collected, dec!(1441.00));

        // 3. Create MA invoice and apply client credit
        let inv = dal
            .create_document(
                CreateDocumentInput {
                    client_id: client.id,
                    doc_type: "Invoice".to_string(),
                    issue_date: "2026-11-28".to_string(),
                    currency: Some("HKD".to_string()),
                    discount_amount: None,
                    items: vec![DocumentItemInput {
                        item_code: Some("MA".to_string()),
                        description: "Monthly MA Fee".to_string(),
                        quantity: dec!(1),
                        unit: "mo".to_string(),
                        unit_price: dec!(3000.00),
                        discount_rate: dec!(0),
                    }],
                    ..Default::default()
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();
        assert_eq!(inv.total_amount, dec!(3000.00));

        let updated_inv = dal
            .apply_other_income_credits_to_invoice(inv.id, vec![credit.id], ActorSource::Gui)
            .await
            .unwrap();
        assert_eq!(updated_inv.total_amount, dec!(2337.00));
        assert_eq!(
            dal.list_other_income(Some(client.id), true).await.unwrap().len(),
            0
        );

        // 4. Deleting the invoice releases the credit back to available
        dal.delete_document(inv.id, ActorSource::Gui).await.unwrap();
        let released = dal.list_other_income(Some(client.id), true).await.unwrap();
        assert_eq!(released.len(), 1);
        assert_eq!(released[0].id, credit.id);
    }

    #[tokio::test]
    async fn test_legacy_code_normalization_and_custom_vendor_preservation() {
        let payment_cases = [
            ("", "bank_transfer"),
            ("   ", "bank_transfer"),
            ("Bank Transfer", "bank_transfer"),
            ("bank transfer", "bank_transfer"),
            ("TT Bank Transfer", "wire_transfer"),
            ("Wire / TT Bank Transfer", "wire_transfer"),
            ("FPS", "instant_payment"),
            ("Instant Payment", "instant_payment"),
            ("Cheque", "cheque"),
            ("PayPal", "paypal"),
            ("Bank Transfer / Cheque", "bank_or_cheque"),
            ("wire_transfer", "wire_transfer"),
        ];
        for (input, expected) in payment_cases {
            assert_eq!(
                crate::models::normalize_payment_method(input),
                expected,
                "normalize_payment_method failed for {:?}",
                input
            );
        }

        let channel_cases = [
            ("Payment Platform", "payment_platform"),
            ("App Store / In-App Purchase", "app_store"),
            ("Advertising Revenue", "advertising"),
            ("Sponsorship / Donation", "sponsorship"),
            ("Donation / Grant", "sponsorship"),
            ("Affiliate / Referral", "affiliate"),
            ("Partner / Vendor Rebate", "rebate"),
            ("Cloud / Partner Rebate", "rebate"),
            ("Instant Payment / Mobile Wallet", "instant_payment"),
            ("PayMe / FPS", "instant_payment"),
            ("Bank Interest", "bank_interest"),
            ("Grant / Subsidy", "grant"),
            ("Other", "other"),
            // User-configured custom vendor names must be preserved verbatim at write time
            ("Stripe", "Stripe"),
            ("PayPal", "PayPal"),
            ("Google AdMob", "Google AdMob"),
            ("Apple App Store (IAP)", "Apple App Store (IAP)"),
            ("Google Play (IAP)", "Google Play (IAP)"),
            ("GitHub Sponsors / Ko-fi", "GitHub Sponsors / Ko-fi"),
            ("Custom Partner Channel", "Custom Partner Channel"),
        ];
        for (input, expected) in channel_cases {
            assert_eq!(
                crate::models::normalize_other_income_channel(input),
                expected,
                "normalize_other_income_channel failed for {:?}",
                input
            );
        }

        let attachment_cases = [
            (None, "other_document"),
            (Some(""), "other_document"),
            (Some("   "), "other_document"),
            (Some("Other"), "other_document"),
            (Some("Other Document"), "other_document"),
            (Some("Purchase Order"), "purchase_order"),
            (Some("SLA"), "sla"),
            (Some("Service Level Agreement (SLA)"), "sla"),
            (Some("NDA"), "nda"),
            (Some("Non-Disclosure Agreement (NDA)"), "nda"),
            (Some("PaymentProof"), "payment_proof"),
            (Some("software_license"), "software_license"),
        ];
        for (input, expected) in attachment_cases {
            assert_eq!(
                crate::models::normalize_attachment_type(input),
                expected,
                "normalize_attachment_type failed for {:?}",
                input
            );
        }

        let dal = setup_test_dal().await;
        let custom_vendor_entry = dal
            .create_other_income(
                CreateOtherIncomeInput {
                    income_date: "2026-11-30".to_string(),
                    channel: "Stripe".to_string(),
                    title: "Custom Vendor Payout".to_string(),
                    original_currency: "USD".to_string(),
                    gross_amount: dec!(100.00),
                    platform_fee: dec!(3.20),
                    exchange_rate: None,
                    settlement_currency: Some("USD".to_string()),
                    net_settled_amount: dec!(96.80),
                    ..Default::default()
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();
        assert_eq!(custom_vendor_entry.channel, "Stripe");

        // Test update_other_income write path: generic category normalizes, custom vendor is preserved
        let updated_generic = dal
            .update_other_income(
                custom_vendor_entry.id,
                UpdateOtherIncomeInput {
                    income_date: "2026-11-30".to_string(),
                    channel: "Payment Platform".to_string(),
                    title: "Normalized Category Payout".to_string(),
                    original_currency: "USD".to_string(),
                    gross_amount: dec!(100.00),
                    platform_fee: dec!(3.20),
                    exchange_rate: None,
                    settlement_currency: Some("USD".to_string()),
                    net_settled_amount: dec!(96.80),
                    ..Default::default()
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();
        assert_eq!(updated_generic.channel, "payment_platform");

        let updated_vendor = dal
            .update_other_income(
                custom_vendor_entry.id,
                UpdateOtherIncomeInput {
                    income_date: "2026-11-30".to_string(),
                    channel: "PayPal".to_string(),
                    title: "Custom PayPal Vendor Payout".to_string(),
                    original_currency: "USD".to_string(),
                    gross_amount: dec!(100.00),
                    platform_fee: dec!(3.20),
                    exchange_rate: None,
                    settlement_currency: Some("USD".to_string()),
                    net_settled_amount: dec!(96.80),
                    ..Default::default()
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();
        assert_eq!(updated_vendor.channel, "PayPal");

        // Test record_payment and update_payment write paths
        let client = dal
            .create_client(
                CreateClientInput {
                    company_name: "Migration & Normalization Test Co.".to_string(),
                    ..Default::default()
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();
        let inv = dal
            .create_document(
                CreateDocumentInput {
                    client_id: client.id,
                    doc_type: "Invoice".to_string(),
                    issue_date: "2026-11-30".to_string(),
                    currency: Some("USD".to_string()),
                    items: vec![DocumentItemInput {
                        item_code: None,
                        description: "Consulting Service".to_string(),
                        quantity: dec!(1),
                        unit: "lot".to_string(),
                        unit_price: dec!(500.00),
                        discount_rate: dec!(0),
                    }],
                    ..Default::default()
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();
        let pay_res = dal
            .record_payment(
                inv.id,
                RecordPaymentInput {
                    payment_date: "2026-11-30".to_string(),
                    amount: dec!(500.00),
                    bank_charge: None,
                    net_amount: None,
                    payment_method: "TT Bank Transfer".to_string(),
                    reference_no: Some("REF-01".to_string()),
                    generate_receipt: false,
                    notes: None,
                },
                ActorSource::Cli,
            )
            .await
            .unwrap();
        assert_eq!(pay_res.payment.payment_method, "wire_transfer");

        let updated_pmt = dal
            .update_payment(
                pay_res.payment.id,
                UpdatePaymentInput {
                    payment_date: "2026-11-30".to_string(),
                    amount: dec!(500.00),
                    bank_charge: None,
                    net_amount: None,
                    payment_method: "FPS".to_string(),
                    reference_no: Some("REF-02".to_string()),
                    notes: None,
                },
                ActorSource::Cli,
            )
            .await
            .unwrap();
        assert_eq!(updated_pmt.payment_method, "instant_payment");

        // Test REV006 database migration execution on seeded legacy rows
        sqlx::query("UPDATE other_income SET channel = 'Google AdMob' WHERE id = ?;")
            .bind(custom_vendor_entry.id)
            .execute(&dal.pool)
            .await
            .unwrap();
        sqlx::query("UPDATE payments SET payment_method = 'Bank Transfer / Cheque' WHERE id = ?;")
            .bind(pay_res.payment.id)
            .execute(&dal.pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO client_attachments (client_id, file_name, category, attachment_type, file_path, file_size) VALUES (?, 'po.pdf', 'Client', 'Purchase Order', 'po.pdf', 128);",
        )
        .bind(client.id)
        .execute(&dal.pool)
        .await
        .unwrap();
        sqlx::query("DELETE FROM schema_revisions WHERE rev_code = 'REV006';")
            .execute(&dal.pool)
            .await
            .unwrap();

        crate::db::apply_pending_revisions(&dal.pool).await.unwrap();

        let migrated_oi = dal
            .list_other_income(None, false)
            .await
            .unwrap()
            .into_iter()
            .find(|e| e.id == custom_vendor_entry.id)
            .unwrap();
        assert_eq!(migrated_oi.channel, "advertising");

        let migrated_pmts = dal.list_document_payments(inv.id).await.unwrap();
        assert_eq!(migrated_pmts[0].payment_method, "bank_or_cheque");

        let migrated_atts = dal.list_client_attachments(client.id).await.unwrap();
        assert_eq!(migrated_atts[0].attachment_type, "purchase_order");

        let rev6_row: Option<(String,)> =
            sqlx::query_as("SELECT rev_code FROM schema_revisions WHERE rev_code = 'REV006'")
                .fetch_optional(&dal.pool)
                .await
                .unwrap();
        assert!(rev6_row.is_some());
    }

    #[tokio::test]
    async fn test_update_manday_log_reassign_package() {
        let dal = setup_test_dal().await;
        let client = dal
            .create_client(
                CreateClientInput {
                    customer_no: Some("077".to_string()),
                    company_name: "Reassign Test Co".to_string(),
                    contact_person: None,
                    email: None,
                    phone: None,
                    billing_address: None,
                    is_visible: Some(true),
                    status: None,
                    notes: None,
                    projects: None,
                    case_pattern: None,
                    payment_term: None,
                    external_source: None,
                    external_id: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        let pkg_a = dal
            .create_package(
                CreateMandayPackageInput {
                    client_id: client.id,
                    invoice_id: None,
                    package_name: "Pkg A (INV-001)".to_string(),
                    project_name: None,
                    purchased_days: dec!(10.00),
                    unit_rate: dec!(500.00),
                    purchase_date: "2026-01-01".to_string(),
                    expiry_date: None,
                    notes: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        let pkg_b = dal
            .create_package(
                CreateMandayPackageInput {
                    client_id: client.id,
                    invoice_id: None,
                    package_name: "Pkg B (INV-002)".to_string(),
                    project_name: None,
                    purchased_days: dec!(10.00),
                    unit_rate: dec!(500.00),
                    purchase_date: "2026-06-01".to_string(),
                    expiry_date: None,
                    notes: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        let res = dal
            .deduct_task(
                DeductMandayInput {
                    client_id: client.id,
                    package_id: Some(pkg_a.id),
                    project_name: None,
                    task_date: "2026-12-09".to_string(),
                    task_title: "Enhancement Task".to_string(),
                    task_description: None,
                    performed_by: Some("Alex".to_string()),
                    days_spent: dec!(9.80),
                    reference_no: None,
                    allow_overage: false,
                    dry_run: false,
                    external_source: None,
                    external_id: None,
                    hide_qty_price: false,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();
        let log_id = res.logs_created[0].id;

        let updated = dal
            .update_log(
                log_id,
                UpdateMandayLogInput {
                    package_id: Some(pkg_b.id),
                    task_date: "2026-12-09".to_string(),
                    task_title: "Enhancement Task".to_string(),
                    performed_by: Some("Alex".to_string()),
                    days_spent: dec!(4.50),
                    reference_no: Some("REF-1".to_string()),
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();
        assert_eq!(updated.package_id, Some(pkg_b.id));
        assert_eq!(updated.balance_after, dec!(5.50));

        let summary = dal.get_client_summary(client.id).await.unwrap();
        let p_a = summary.packages.iter().find(|p| p.id == pkg_a.id).unwrap();
        let p_b = summary.packages.iter().find(|p| p.id == pkg_b.id).unwrap();
        assert_eq!(p_a.consumed_days, dec!(0.00));
        assert_eq!(p_a.remaining_days, dec!(10.00));
        assert_eq!(p_a.status, "Active");
        assert_eq!(p_b.consumed_days, dec!(4.50));
        assert_eq!(p_b.remaining_days, dec!(5.50));
        assert_eq!(p_b.status, "Active");
    }

    #[test]
    fn test_resolve_office_open_command_tiers_and_dotx() {
        use crate::pdf_engine::{
            PdfConverterDiagnostics, PdfConverterEngine, PdfConverterTierInfo,
        };

        let tmp_base = std::env::temp_dir().join(format!(
            "ec_lo_test_{}",
            uuid::Uuid::new_v4().simple()
        ));
        let lo_dir = tmp_base.join("My Folder (1)").join("LibreOfficePortable");
        let port_soffice = lo_dir
            .join("App")
            .join("libreoffice")
            .join("program")
            .join("soffice.exe");
        std::fs::create_dir_all(port_soffice.parent().unwrap()).unwrap();

        let uri = PdfConverterEngine::path_to_file_uri(&lo_dir);
        assert!(uri.starts_with("file:///"));
        assert!(uri.contains("My%20Folder%20%281%29"));

        let port_soffice_str = port_soffice.to_string_lossy().to_string();
        let dotx_path = tmp_base.join("Invoice.dotx");
        let docx_path = tmp_base.join("Sample.docx");
        let pdf_path = tmp_base.join("Sample.pdf");

        let make_diag = |t1: Option<&str>, t2: Option<&str>, t3: Option<&str>| {
            PdfConverterDiagnostics {
                selected_tier_id: "test".to_string(),
                selected_tier_name: "Test".to_string(),
                tiers: vec![
                    PdfConverterTierInfo {
                        tier: 1,
                        id: "ms_word_com".to_string(),
                        name: "Word".to_string(),
                        available: t1.is_some(),
                        executable_path: t1.map(|s| s.to_string()),
                    },
                    PdfConverterTierInfo {
                        tier: 2,
                        id: "system_libreoffice".to_string(),
                        name: "Sys LO".to_string(),
                        available: t2.is_some(),
                        executable_path: t2.map(|s| s.to_string()),
                    },
                    PdfConverterTierInfo {
                        tier: 3,
                        id: "portable_libreoffice".to_string(),
                        name: "Portable LO".to_string(),
                        available: t3.is_some(),
                        executable_path: t3.map(|s| s.to_string()),
                    },
                ],
            }
        };

        // 1. Only Tier 3 (LibreOffice Portable) available: both .dotx and .docx launch soffice.exe with -env:UserInstallation & -o; .pdf returns None
        let diag_t3 = make_diag(None, None, Some(&port_soffice_str));
        let (prog, args) =
            PdfConverterEngine::resolve_office_open_command(&diag_t3, &dotx_path)
                .expect("Tier 3 handles .dotx");
        assert_eq!(prog, port_soffice_str);
        assert!(args.iter().any(|a| a.starts_with("-env:UserInstallation=file:///")));
        assert!(args.contains(&"-o".to_string()));

        let (prog_docx, args_docx) =
            PdfConverterEngine::resolve_office_open_command(&diag_t3, &docx_path)
                .expect("Tier 3 handles .docx");
        assert_eq!(prog_docx, port_soffice_str);
        assert!(args_docx.iter().any(|a| a.starts_with("-env:UserInstallation=file:///")));
        assert!(args_docx.contains(&"-o".to_string()));
        assert!(PdfConverterEngine::resolve_office_open_command(&diag_t3, &pdf_path).is_none());

        // 2. Tier 1 (MS Word) available: .dotx launches WINWORD.EXE directly without /t; .docx falls back to Windows default (None)
        let winword = r"C:\Program Files\Microsoft Office\root\Office16\WINWORD.EXE";
        let diag_t1 = make_diag(Some(winword), None, Some(&port_soffice_str));
        let (prog_t1, args_t1) =
            PdfConverterEngine::resolve_office_open_command(&diag_t1, &dotx_path)
                .expect("Tier 1 handles .dotx direct edit");
        assert_eq!(prog_t1, winword);
        assert_eq!(args_t1.len(), 1);
        assert!(args_t1[0].ends_with("Invoice.dotx"));
        assert!(PdfConverterEngine::resolve_office_open_command(&diag_t1, &docx_path).is_none());

        // 3. Tier 2 (System LibreOffice) available and Tier 1 unavailable: .dotx uses sys soffice -o; .docx returns None
        let sys_lo = r"C:\Program Files\LibreOffice\program\soffice.exe";
        let diag_t2 = make_diag(None, Some(sys_lo), Some(&port_soffice_str));
        let (prog_t2, args_t2) =
            PdfConverterEngine::resolve_office_open_command(&diag_t2, &dotx_path)
                .expect("Tier 2 handles .dotx direct edit");
        assert_eq!(prog_t2, sys_lo);
        assert_eq!(args_t2[0], "-o");
        assert!(args_t2[1].ends_with("Invoice.dotx"));
        assert!(PdfConverterEngine::resolve_office_open_command(&diag_t2, &docx_path).is_none());

        let _ = std::fs::remove_dir_all(&tmp_base);
    }

    #[tokio::test]
    async fn test_quotation_appendix_image_injected_inside_remarks_box() {
        let dal = setup_test_dal().await;
        dal.ensure_default_templates().await.unwrap();
        let company = dal.get_company_profile().await.unwrap();
        let client = dal
            .create_client(
                CreateClientInput {
                    customer_no: Some("029".to_string()),
                    company_name: "Hospital Demo Ltd".to_string(),
                    contact_person: Some("Dr. Ho".to_string()),
                    email: None,
                    phone: None,
                    billing_address: None,
                    is_visible: Some(true),
                    status: None,
                    notes: None,
                    projects: None,
                    case_pattern: None,
                    payment_term: None,
                    external_source: None,
                    external_id: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        let quote = dal
            .create_document(
                CreateDocumentInput {
                    client_id: client.id,
                    doc_type: "Quotation".to_string(),
                    custom_doc_number: Some("2026_004".to_string()),
                    reference: Some("Training System".to_string()),
                    issue_date: "2026-12-11".to_string(),
                    due_date: None,
                    currency: Some("HKD".to_string()),
                    discount_amount: Some(dec!(0.00)),
                    terms_conditions: Some("Payment Terms: 100% upon system launch.".to_string()),
                    notes: None,
                    appendix_title: Some("Appendix 1 - In-Memory Staff Store".to_string()),
                    appendix_image_data: Some(
                        "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=".to_string(),
                    ),
                    hide_qty_price: true,
                    target_completion_date: None,
                    is_locked: false,
                    items: vec![DocumentItemInput {
                        item_code: Some("TS-ENH".to_string()),
                        description: "Enhancement".to_string(),
                        quantity: dec!(1.00),
                        unit: "lot".to_string(),
                        unit_price: dec!(10800.00),
                        discount_rate: dec!(0.00),
                    }],
                    ..Default::default()
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        let tpl = dal
            .list_templates()
            .await
            .unwrap()
            .into_iter()
            .find(|t| t.doc_type == "Quotation" && t.is_default)
            .expect("default Quotation template");
        let out_docx = dal.config.vault_root.join("test_quote_remarks_appendix.docx");
        crate::docx_engine::DocxTemplateEngine::render_document(
            &tpl.file_path,
            &out_docx,
            &company,
            &client,
            &quote,
            "YYYY-MM-DD",
            "always_2dp",
            "HKD",
        )
        .expect("render quotation docx");

        let file = std::fs::File::open(&out_docx).unwrap();
        let mut zip = zip::ZipArchive::new(file).unwrap();
        let mut doc_xml = String::new();
        std::io::Read::read_to_string(&mut zip.by_name("word/document.xml").unwrap(), &mut doc_xml)
            .unwrap();

        let terms_pos = doc_xml
            .find("Payment Terms:")
            .expect("terms prefix present");
        assert!(
            doc_xml.contains("100% upon system launch."),
            "terms body present"
        );
        let title_pos = doc_xml
            .find("Appendix 1 - In-Memory Staff Store")
            .expect("appendix title present");
        let img_pos = doc_xml
            .find("rIdAppendixImg")
            .expect("appendix image drawing present");
        let sign_pos = doc_xml
            .find("To accept this quotation")
            .expect("signature block present");

        assert!(
            terms_pos < title_pos && title_pos < img_pos && img_pos < sign_pos,
            "Appendix title and image must appear after Terms and before signature block"
        );
        assert!(
            !doc_xml[terms_pos..img_pos].contains("</w:tc>"),
            "Appendix image must reside inside the same Remarks <w:tc> cell as TermsConditions"
        );
        let after_img_tc_close = img_pos + doc_xml[img_pos..].find("</w:tc>").expect("closing </w:tc>");
        assert!(
            doc_xml[..after_img_tc_close].trim_end().ends_with("</w:p>"),
            "Remarks <w:tc> must end with </w:p> before </w:tc>"
        );
    }

    #[tokio::test]
    async fn test_commit_attachment_reuses_identical_existing_file_and_suffixes_collision() {
        let dal = setup_test_dal().await;
        let income_dir = dal.config.vault_root.join("income_records");
        std::fs::create_dir_all(&income_dir).unwrap();
        dal.update_export_preferences(
            None,
            "standard",
            Some(income_dir.to_string_lossy().to_string()),
            None,
            None,
            None,
            None,
            ActorSource::Gui,
        )
        .await
        .unwrap();

        let client = dal
            .create_client(
                CreateClientInput {
                    customer_no: Some("022".to_string()),
                    company_name: "Test Client Ltd".to_string(),
                    contact_person: None,
                    email: None,
                    phone: None,
                    billing_address: None,
                    is_visible: Some(true),
                    status: None,
                    notes: None,
                    projects: None,
                    case_pattern: None,
                    payment_term: None,
                    external_source: None,
                    external_id: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        let orig_bytes = b"%PDF-1.4 ORIGINAL_PROOF";
        let existing_file = income_dir.join("IN_20261211.pdf");
        std::fs::write(&existing_file, orig_bytes).unwrap();

        // 1. Committing identical content reuses the pre-existing file without overwriting it
        let staged1 = dal
            .stage_attachment("IN_20261211.pdf", orig_bytes)
            .await
            .unwrap();
        let att1 = dal
            .commit_attachment(
                client.id,
                &staged1.staging_token,
                "PaymentProof",
                Some("scanned_cheque".to_string()),
                Some("Proof 1".to_string()),
                ActorSource::Gui,
            )
            .await
            .unwrap();
        assert_eq!(att1.file_path, existing_file.to_string_lossy());
        assert!(!std::path::Path::new(&staged1.staging_path).exists());
        assert_eq!(std::fs::read(&existing_file).unwrap(), orig_bytes);

        // 2. Committing the same identical file again for the same client reuses the DB row
        let staged2 = dal
            .stage_attachment("IN_20261211.pdf", orig_bytes)
            .await
            .unwrap();
        let att2 = dal
            .commit_attachment(
                client.id,
                &staged2.staging_token,
                "PaymentProof",
                Some("scanned_cheque".to_string()),
                Some("Proof 1 updated".to_string()),
                ActorSource::Gui,
            )
            .await
            .unwrap();
        assert_eq!(att2.id, att1.id);

        // 3. Committing different content with the same filename gets a non-destructive " (2)" suffix
        let second_bytes = b"%PDF-1.4 SECOND_DISTINCT_PROOF";
        let staged3 = dal
            .stage_attachment("IN_20261211.pdf", second_bytes)
            .await
            .unwrap();
        let att3 = dal
            .commit_attachment(
                client.id,
                &staged3.staging_token,
                "PaymentProof",
                Some("scanned_cheque".to_string()),
                Some("Proof 2".to_string()),
                ActorSource::Gui,
            )
            .await
            .unwrap();
        assert_eq!(att3.file_name, "IN_20261211 (2).pdf");
        assert_ne!(att3.id, att1.id);
        assert_eq!(std::fs::read(&existing_file).unwrap(), orig_bytes);
        assert_eq!(
            std::fs::read(income_dir.join("IN_20261211 (2).pdf")).unwrap(),
            second_bytes
        );
    }

    #[tokio::test]
    async fn test_manday_quotation_table_prepared_blocks_and_remarks_autofit() {
        let dal = setup_test_dal().await;
        dal.ensure_default_templates().await.unwrap();

        let company = dal
            .update_company_profile(
                UpdateCompanyProfileInput {
                    company_name_en: "Vendor Tech Limited".to_string(),
                    phone: Some("+852 3000 1000".to_string()),
                    email: Some("sales@vendor.example.com".to_string()),
                    prepared_by_name: Some("Alex Wong".to_string()),
                    prepared_by_title: Some("Product Director".to_string()),
                    prepared_by_phone: Some("+852 9000 2000".to_string()),
                    prepared_by_email: Some("alex@vendor.example.com".to_string()),
                    ..Default::default()
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        let client = dal
            .create_client(
                CreateClientInput {
                    customer_no: Some("088".to_string()),
                    company_name: "Acme Enterprise Ltd".to_string(),
                    contact_person: Some("Jane Doe".to_string()),
                    email: Some("jane@acme.example.com".to_string()),
                    phone: Some("+852 2000 0000".to_string()),
                    billing_address: Some("100 Example Road".to_string()),
                    is_visible: Some(true),
                    status: None,
                    notes: None,
                    projects: None,
                    case_pattern: None,
                    payment_term: None,
                    external_source: None,
                    external_id: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        // Construct a tall portrait PNG (1240x1754) by patching IHDR width/height bytes.
        let mut png_bytes = crate::docx_engine::DocxTemplateEngine::decode_base64(
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
        )
        .unwrap();
        png_bytes[16..20].copy_from_slice(&1240u32.to_be_bytes());
        png_bytes[20..24].copy_from_slice(&1754u32.to_be_bytes());
        let tall_png_uri = format!(
            "data:image/png;base64,{}",
            crate::pdf_engine::PdfConverterEngine::encode_base64(&png_bytes)
        );

        let quote = dal
            .create_document(
                CreateDocumentInput {
                    client_id: client.id,
                    doc_type: "Quotation".to_string(),
                    custom_doc_number: Some("2026_088".to_string()),
                    reference: Some("Portal Enhancement".to_string()),
                    issue_date: "2026-12-11".to_string(),
                    due_date: None,
                    currency: Some("HKD".to_string()),
                    discount_amount: Some(dec!(1200.00)),
                    discount_label: Some("Special Discount (10% off)".to_string()),
                    terms_conditions: Some(
                        "PAYMENT TERMS: 100% upon system launch.\nVALIDITY: 1 month from quotation date."
                            .to_string(),
                    ),
                    notes: None,
                    prepared_for: Some(
                        "Jane Doe\nOperations Department\nAcme Enterprise Ltd\nTel: +852 2000 0000\nEmail: jane@acme.example.com"
                            .to_string(),
                    ),
                    prepared_by: None,
                    appendix_title: Some("Appendix 1 - Architecture Overview".to_string()),
                    appendix_image_data: Some(tall_png_uri),
                    hide_qty_price: false,
                    manday_table_mode: true,
                    target_completion_date: None,
                    is_locked: false,
                    items: vec![
                        DocumentItemInput {
                            item_code: None,
                            description: "**Man-Day Rate: HKD 6,000 / man-day**".to_string(),
                            quantity: dec!(0.00),
                            unit: "man-days".to_string(),
                            unit_price: dec!(6000.00),
                            discount_rate: dec!(0.00),
                        },
                        DocumentItemInput {
                            item_code: Some("1".to_string()),
                            description: "In-Memory Staff Store Enhancement\na. Encrypt sensitive staff columns\nb. Provide transparent decryption in memory"
                                .to_string(),
                            quantity: dec!(2.00),
                            unit: "man-days".to_string(),
                            unit_price: dec!(6000.00),
                            discount_rate: dec!(0.00),
                        },
                    ],
                    ..Default::default()
                },
                ActorSource::Cli,
            )
            .await
            .unwrap();

        let tpl = dal
            .list_templates()
            .await
            .unwrap()
            .into_iter()
            .find(|t| t.doc_type == "Quotation" && t.is_default)
            .expect("default Quotation template");
        let out_docx = dal.config.vault_root.join("test_manday_quote.docx");
        crate::docx_engine::DocxTemplateEngine::render_document(
            &tpl.file_path,
            &out_docx,
            &company,
            &client,
            &quote,
            "YYYY-MM-DD",
            "always_2dp",
            "HKD",
        )
        .expect("render manday quotation docx");

        let file = std::fs::File::open(&out_docx).unwrap();
        let mut zip = zip::ZipArchive::new(file).unwrap();
        let mut doc_xml = String::new();
        std::io::Read::read_to_string(&mut zip.by_name("word/document.xml").unwrap(), &mut doc_xml)
            .unwrap();

        assert!(doc_xml.contains("Operations Department"));
        assert!(doc_xml.contains("jane@acme.example.com"));
        assert!(doc_xml.contains("Alex Wong"));
        assert!(doc_xml.contains("alex@vendor.example.com"));
        assert!(doc_xml.contains(r#"<w:color w:val="0563C1"/>"#));

        assert!(doc_xml.contains(">Man-Day<"));
        assert!(!doc_xml.contains(">Unit Price (HKD)<"));
        assert!(doc_xml.contains(r#"<w:ind w:left="432"/>"#));
        assert!(doc_xml.contains("Encrypt sensitive staff columns"));

        assert!(doc_xml.contains(">Total<"));
        assert!(doc_xml.contains("$12,000"));
        assert!(doc_xml.contains("Special Discount (10% off)"));
        assert!(doc_xml.contains("-$1,200"));
        assert!(doc_xml.contains("Total Amount After Discount (HKD)"));
        assert!(doc_xml.contains("$10,800"));

        assert!(doc_xml.contains("PAYMENT TERMS:"));
        assert!(doc_xml.contains("VALIDITY:"));
        assert_eq!(doc_xml.matches("100% upon system launch.").count(), 1);

        let extent_pos = doc_xml.find("<wp:extent ").expect("appendix extent");
        let extent_slice = &doc_xml[extent_pos..extent_pos + 80];
        let cy_start = extent_slice.find("cy=\"").expect("cy attr") + 4;
        let cy_end = cy_start + extent_slice[cy_start..].find('"').unwrap();
        let cy_emu: u64 = extent_slice[cy_start..cy_end].parse().unwrap();
        assert!(
            cy_emu <= 5_900_000,
            "Portrait appendix height cy={} EMU must auto-fit cleanly on Page 2",
            cy_emu
        );
    }

    #[tokio::test]
    async fn test_security_sha256_and_authorized_file_open_guard() {
        assert_eq!(
            crate::pdf_engine::PdfConverterEngine::sha256_bytes_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let (ver, url, digest) = crate::pdf_engine::PdfConverterEngine::pinned_tdf_portable_info();
        assert_eq!(ver, "26.2.4");
        assert!(url.contains("26.2.4"));
        assert_eq!(digest.len(), 64);

        let dal = setup_test_dal().await;
        std::fs::create_dir_all(&dal.config.vault_root).unwrap();

        let export_dir = dal.config.vault_root.parent().unwrap().join("custom_exports");
        std::fs::create_dir_all(&export_dir).unwrap();
        dal.update_export_preferences(
            Some(export_dir.to_string_lossy().to_string()),
            "standard",
            None,
            None,
            None,
            None,
            None,
            ActorSource::Gui,
        )
        .await
        .unwrap();

        let vault_pdf = dal.config.vault_root.join("sample.pdf");
        std::fs::write(&vault_pdf, b"%PDF-1.4\n").unwrap();
        assert!(
            crate::api::validate_authorized_local_path(
                &dal,
                &vault_pdf.to_string_lossy(),
                false,
                true,
            )
            .await
            .is_ok()
        );

        let export_docx = export_dir.join("quote.docx");
        std::fs::write(&export_docx, b"PK\x03\x04").unwrap();
        assert!(
            crate::api::validate_authorized_local_path(
                &dal,
                &export_docx.to_string_lossy(),
                false,
                true,
            )
            .await
            .is_ok()
        );

        // SVG and legacy Office formats remain viewable/revealable, but blocked for direct shell opening
        for ext in ["svg", "doc", "xls", "ppt"] {
            let f = dal.config.vault_root.join(format!("sample.{}", ext));
            std::fs::write(&f, b"dummy").unwrap();
            assert!(
                crate::api::validate_authorized_local_path(
                    &dal,
                    &f.to_string_lossy(),
                    false,
                    false,
                )
                .await
                .is_ok(),
                "Expected view/reveal allowed for .{}",
                ext
            );
            assert!(
                matches!(
                    crate::api::validate_authorized_local_path(
                        &dal,
                        &f.to_string_lossy(),
                        true,
                        true,
                    )
                    .await,
                    Err(crate::error::CrmError::AccessDenied(_))
                ),
                "Expected shell open denied for .{}",
                ext
            );
        }

        // Directory is allowed only when allow_directory = true (openLocalFile, not handle_view_file)
        assert!(
            crate::api::validate_authorized_local_path(
                &dal,
                &dal.config.vault_root.to_string_lossy(),
                true,
                true,
            )
            .await
            .is_ok()
        );
        assert!(matches!(
            crate::api::validate_authorized_local_path(
                &dal,
                &dal.config.vault_root.to_string_lossy(),
                false,
                false,
            )
            .await,
            Err(crate::error::CrmError::AccessDenied(_))
        ));

        // Disallowed executable / script extensions inside vault must be blocked
        for ext in ["exe", "bat", "cmd", "ps1"] {
            let bad = dal.config.vault_root.join(format!("payload.{}", ext));
            std::fs::write(&bad, b"echo pwn").unwrap();
            assert!(
                matches!(
                    crate::api::validate_authorized_local_path(
                        &dal,
                        &bad.to_string_lossy(),
                        true,
                        true,
                    )
                    .await,
                    Err(crate::error::CrmError::AccessDenied(_))
                ),
                "Expected AccessDenied for .{}",
                ext
            );
        }

        // Files inside vault/tools must always be blocked
        let tools_dir = dal.config.vault_root.join("tools");
        std::fs::create_dir_all(&tools_dir).unwrap();
        let tools_pdf = tools_dir.join("readme.pdf");
        std::fs::write(&tools_pdf, b"%PDF-1.4\n").unwrap();
        assert!(matches!(
            crate::api::validate_authorized_local_path(
                &dal,
                &tools_pdf.to_string_lossy(),
                true,
                true,
            )
            .await,
            Err(crate::error::CrmError::AccessDenied(_))
        ));

        // Files outside authorized vault/export roots must be blocked
        let outside_pdf = std::env::temp_dir()
            .join(format!("ec_outside_{}.pdf", uuid::Uuid::new_v4().simple()));
        std::fs::write(&outside_pdf, b"%PDF-1.4\n").unwrap();
        let outside_res = crate::api::validate_authorized_local_path(
            &dal,
            &outside_pdf.to_string_lossy(),
            true,
            true,
        )
        .await;
        let _ = std::fs::remove_file(&outside_pdf);
        assert!(matches!(
            outside_res,
            Err(crate::error::CrmError::AccessDenied(_))
        ));

        // mailto UTF-8 byte percent-encoding test (Traditional Chinese + curly apostrophe)
        assert_eq!(
            crate::repositories::urlencoding_simple("報價單’s"),
            "%E5%A0%B1%E5%83%B9%E5%96%AE%E2%80%99s"
        );
    }

    #[tokio::test]
    async fn test_quotation_table_cleanup_and_conditional_remarks_page_break() {
        use std::io::{Read, Write};

        let dal = setup_test_dal().await;
        let company = dal.get_company_profile().await.unwrap();
        let client = dal
            .create_client(
                CreateClientInput {
                    customer_no: Some("088".to_string()),
                    company_name: "Demo Solutions Ltd".to_string(),
                    contact_person: Some("Jordan Lee".to_string()),
                    email: Some("jordan@demo.example.com".to_string()),
                    phone: Some("+852 2000 1234".to_string()),
                    billing_address: Some("100 Example Road, Central".to_string()),
                    is_visible: Some(true),
                    status: Some("Active".to_string()),
                    notes: None,
                    projects: None,
                    case_pattern: None,
                    payment_term: None,
                    external_source: None,
                    external_id: None,
                },
                ActorSource::Cli,
            )
            .await
            .unwrap();

        let tpls = dal.list_templates().await.unwrap();
        let tpl_en = tpls
            .iter()
            .find(|t| t.file_name == "Quotation.dotx")
            .expect("Quotation.dotx");
        let tpl_tc = tpls
            .iter()
            .find(|t| t.file_name == "Starter_Quotation_TC.docx")
            .expect("Starter_Quotation_TC.docx");

        let png_uri = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=".to_string();
        let tr_re = regex::Regex::new(r"(?s)<w:tr\b[^>]*>.*?</w:tr>").unwrap();
        let tc_re = regex::Regex::new(r"(?s)<w:tc\b[^>]*>.*?</w:tc>").unwrap();
        let tbl_re = regex::Regex::new(r"(?s)<w:tbl\b[^>]*>.*?</w:tbl>").unwrap();
        let tag_re = regex::Regex::new(r"<[^>]+>").unwrap();

        // Build a synthetic Legacy_Quotation.dotx fixture re-injecting the 7 blank rows,
        // `Sub Total w/ Discount`, `Additional Items` + 2 blank rows, and hardcoded Remarks page break.
        let legacy_tpl_path = dal.config.vault_root.join("Legacy_Quotation.dotx");
        {
            let empty_row = r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="1345" w:type="dxa"/></w:tcPr><w:p/></w:tc><w:tc><w:tcPr><w:tcW w:w="3960" w:type="dxa"/></w:tcPr><w:p/></w:tc><w:tc><w:tcPr><w:tcW w:w="1636" w:type="dxa"/></w:tcPr><w:p/></w:tc><w:tc><w:tcPr><w:tcW w:w="1843" w:type="dxa"/></w:tcPr><w:p/></w:tc><w:tc><w:tcPr><w:tcW w:w="1672" w:type="dxa"/></w:tcPr><w:p/></w:tc></w:tr>"#;
            let legacy_sub_disc = r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="8784" w:type="dxa"/><w:gridSpan w:val="4"/></w:tcPr><w:p><w:r><w:t>Sub Total w/ Discount</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="1672" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>{{GrandTotal}}</w:t></w:r></w:p></w:tc></w:tr>"#;
            let legacy_add_banner = r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="10456" w:type="dxa"/><w:gridSpan w:val="5"/></w:tcPr><w:p><w:r><w:t>Additional Items</w:t></w:r></w:p></w:tc></w:tr>"#;

            let src_file = std::fs::File::open(&tpl_en.file_path).unwrap();
            let mut src_zip = zip::ZipArchive::new(src_file).unwrap();
            let dst_file = std::fs::File::create(&legacy_tpl_path).unwrap();
            let mut dst_zip = zip::ZipWriter::new(dst_file);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);

            for i in 0..src_zip.len() {
                let mut entry = src_zip.by_index(i).unwrap();
                let name = entry.name().unwrap().to_string();
                let mut buf = Vec::new();
                entry.read_to_end(&mut buf).unwrap();
                if name == "word/document.xml" {
                    let mut xml = crate::docx_engine::DocxTemplateEngine::coalesce_split_tags(
                        &String::from_utf8_lossy(&buf),
                    );
                    let fillers = empty_row.repeat(7);
                    let sub_pos = xml.find("Sub Total").expect("Sub Total row");
                    let sub_tr_start = xml[..sub_pos].rfind("<w:tr").unwrap();
                    xml.insert_str(sub_tr_start, &fillers);

                    let total_pos = xml.rfind("Total ").unwrap();
                    let total_tr_start = xml[..total_pos].rfind("<w:tr").unwrap();
                    let add_block = format!("{}{}{}", legacy_sub_disc, legacy_add_banner, empty_row.repeat(2));
                    xml.insert_str(total_tr_start, &add_block);

                    let rem_tbl_start = tbl_re
                        .find_iter(&xml)
                        .find(|m| {
                            m.as_str().contains("{{TermsConditions}}")
                                || m.as_str().contains("{{Notes}}")
                        })
                        .expect("Remarks table")
                        .start();
                    xml.insert_str(
                        rem_tbl_start,
                        r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#,
                    );
                    buf = xml.into_bytes();
                }
                dst_zip.start_file(&name, opts).unwrap();
                dst_zip.write_all(&buf).unwrap();
            }
            dst_zip.finish().unwrap();
        }

        let render_and_inspect = |tpl_path: &std::path::Path,
                                  tag: &str,
                                  hide_qty_price: bool,
                                  manday_mode: bool,
                                  discount: rust_decimal::Decimal,
                                  appendix: Option<String>| {
            let items = vec![
                DocumentItem {
                    id: 1,
                    document_id: 1,
                    sort_order: 0,
                    item_code: Some("1".to_string()),
                    description: "Core Module Implementation".to_string(),
                    quantity: if manday_mode { dec!(2.00) } else { dec!(1.00) },
                    unit: if manday_mode { "man-days".to_string() } else { "lot".to_string() },
                    unit_price: dec!(6000.00),
                    discount_rate: dec!(0.00),
                    line_total: if manday_mode { dec!(12000.00) } else { dec!(6000.00) },
                },
                DocumentItem {
                    id: 2,
                    document_id: 1,
                    sort_order: 1,
                    item_code: Some("2".to_string()),
                    description: "UAT & Deployment Support".to_string(),
                    quantity: dec!(1.00),
                    unit: if manday_mode { "man-days".to_string() } else { "lot".to_string() },
                    unit_price: dec!(6000.00),
                    discount_rate: dec!(0.00),
                    line_total: dec!(6000.00),
                },
            ];
            let subtotal: rust_decimal::Decimal = items.iter().map(|i| i.line_total).sum();
            let total = (subtotal - discount).max(rust_decimal::Decimal::ZERO);
            let doc = Document {
                id: 1,
                client_id: client.id,
                doc_type: "Quotation".to_string(),
                doc_number: "Q#2026-00001".to_string(),
                base_number: "Q#2026-00001".to_string(),
                variant_tag: String::new(),
                revision_parent_id: None,
                is_latest_revision: true,
                reference: Some("Portal Quote".to_string()),
                parent_id: None,
                issue_date: "2026-12-18".to_string(),
                due_date: None,
                currency: "HKD".to_string(),
                subtotal,
                discount_amount: discount,
                total_amount: total,
                paid_amount: dec!(0.00),
                status: "Draft".to_string(),
                terms_conditions: Some("Payment Terms: 100% upon delivery.".to_string()),
                notes: None,
                docx_path: None,
                pdf_path: None,
                items,
                appendix_title: appendix.as_ref().map(|_| "Appendix 1".to_string()),
                appendix_image_data: appendix,
                hide_qty_price,
                target_completion_date: None,
                is_locked: false,
                manday_table_mode: manday_mode,
                discount_label: None,
                prepared_for: None,
                prepared_by: None,
                recurring_schedule_id: None,
                settled_by_mandays: false,
            };

            let out_docx = dal.config.vault_root.join(format!("out_{}.docx", tag));
            crate::docx_engine::DocxTemplateEngine::render_document(
                tpl_path,
                &out_docx,
                &company,
                &client,
                &doc,
                "YYYY-MM-DD",
                "always_2dp",
                "HKD",
            )
            .expect("render quotation");

            let f = std::fs::File::open(&out_docx).unwrap();
            let mut z = zip::ZipArchive::new(f).unwrap();
            let mut xml = String::new();
            z.by_name("word/document.xml").unwrap().read_to_string(&mut xml).unwrap();
            let tbls: Vec<_> = tbl_re.find_iter(&xml).collect();
            assert_eq!(tbls.len(), 4, "{}: expected 4 tables", tag);
            let t2_rows: Vec<String> = tr_re
                .find_iter(tbls[2].as_str())
                .map(|m| m.as_str().to_string())
                .collect();
            let row_texts: Vec<String> = t2_rows
                .iter()
                .map(|r| tag_re.replace_all(r, "").trim().to_string())
                .collect();
            let header_col_count = tc_re.find_iter(&t2_rows[0]).count();
            let between = xml[tbls[2].end()..tbls[3].start()].to_string();
            (header_col_count, row_texts, between)
        };

        for (label, tpl_path) in [
            ("legacy", legacy_tpl_path.as_path()),
            ("cleaned_en", std::path::Path::new(&tpl_en.file_path)),
            ("cleaned_tc", std::path::Path::new(&tpl_tc.file_path)),
        ] {
            // 1. Standard mode, discount = 0, no appendix
            let (cols, rows, between) = render_and_inspect(
                tpl_path,
                &format!("{}_std_no_disc_no_app", label),
                false,
                false,
                dec!(0.00),
                None,
            );
            assert_eq!(cols, 5, "{}: standard table must keep 5 columns", label);
            assert_eq!(rows.len(), 4, "{}: expected 1 header + 2 items + 1 Total row, got {:?}", label, rows);
            assert!(rows.iter().all(|r| !r.is_empty()), "{}: unexpected empty row in {:?}", label, rows);
            assert!(!rows.iter().any(|r| r.contains("Additional Items") || r.contains("附加選購項目")));
            assert!(!rows.iter().any(|r| r.contains("Sub Total") || r.contains("Discount") || r.contains("折扣") || r.contains("折後總計")));
            assert!(!between.contains(r#"w:type="page""#), "{}: no page break expected when appendix is None", label);
            assert!(between.contains("<w:p"), "{}: spacer paragraph must remain between Table 2 and Remarks", label);

            // 2. Simplified mode (hide_qty_price = true), discount = 1200, no appendix
            let (cols, rows, between) = render_and_inspect(
                tpl_path,
                &format!("{}_simp_disc_no_app", label),
                true,
                false,
                dec!(1200.00),
                None,
            );
            assert_eq!(cols, 3, "{}: simplified table must strip Quantity & Unit Price", label);
            assert_eq!(rows.len(), 6, "{}: expected 1 header + 2 items + Sub Total + Discount + Total, got {:?}", label, rows);
            assert!(rows.iter().all(|r| !r.is_empty()), "{}: unexpected empty row", label);
            assert!(!rows.iter().any(|r| r.contains("Additional Items") || r.contains("附加選購項目")));
            assert!(!rows.iter().any(|r| r.contains("Sub Total w/ Discount") || r.contains("折後總計") || r.contains("Net Total")));
            assert!(rows.iter().any(|r| r.contains("Sub Total")));
            assert!(rows.iter().any(|r| r.contains("Discount") || r.contains("折扣")));
            assert!(!between.contains(r#"w:type="page""#), "{}: no page break expected when appendix is None", label);

            // 3. Standard & simplified modes WITH appendix image -> page break must exist before Remarks
            let (_, _, between_std_app) = render_and_inspect(
                tpl_path,
                &format!("{}_std_with_app", label),
                false,
                false,
                dec!(0.00),
                Some(png_uri.clone()),
            );
            assert!(between_std_app.contains(r#"w:type="page""#), "{}: standard + appendix must preserve/inject page break before Remarks", label);

            let (cols_simp, _, between_simp_app) = render_and_inspect(
                tpl_path,
                &format!("{}_simp_with_app", label),
                true,
                false,
                dec!(1200.00),
                Some(png_uri.clone()),
            );
            assert_eq!(cols_simp, 3);
            assert!(between_simp_app.contains(r#"w:type="page""#), "{}: simplified + appendix must preserve/inject page break before Remarks", label);

            // 4. Man-Day table mode with discount, without and with appendix image
            let (cols_md, rows_md_no_app, between_md_no_app) = render_and_inspect(
                tpl_path,
                &format!("{}_manday_no_app", label),
                false,
                true,
                dec!(1200.00),
                None,
            );
            assert_eq!(cols_md, 3, "{}: manday table must have 3 columns", label);
            assert!(rows_md_no_app[0].contains("Man-Day"), "{}: manday header missing", label);
            assert!(rows_md_no_app.iter().any(|r| r.contains("Total Amount (HKD)")));
            assert!(rows_md_no_app.iter().any(|r| r.contains("Total Amount After Discount (HKD)")));
            assert!(!between_md_no_app.contains(r#"w:type="page""#), "{}: manday without appendix must not have page break", label);

            let (_, _, between_md_app) = render_and_inspect(
                tpl_path,
                &format!("{}_manday_with_app", label),
                false,
                true,
                dec!(1200.00),
                Some(png_uri.clone()),
            );
            assert!(between_md_app.contains(r#"w:type="page""#), "{}: manday with appendix must have page break before Remarks", label);
        }

        // 5. Non-Quotation (Invoice & Receipt) isolation: cleanup & page-break sync must NOT alter Invoices or Receipts
        for non_quote_type in ["Invoice", "Receipt"] {
            let nq_doc = Document {
                id: 2,
                client_id: client.id,
                doc_type: non_quote_type.to_string(),
                doc_number: format!("{}-2026-0001", non_quote_type),
                base_number: format!("{}-2026-0001", non_quote_type),
                variant_tag: String::new(),
                revision_parent_id: None,
                is_latest_revision: true,
                reference: Some("Non-Quote Test".to_string()),
                parent_id: None,
                issue_date: "2026-12-18".to_string(),
                due_date: Some("2027-01-17".to_string()),
                currency: "HKD".to_string(),
                subtotal: dec!(6000.00),
                discount_amount: dec!(0.00),
                total_amount: dec!(6000.00),
                paid_amount: dec!(0.00),
                status: "Draft".to_string(),
                terms_conditions: Some("Standard invoice terms.".to_string()),
                notes: None,
                docx_path: None,
                pdf_path: None,
                items: vec![DocumentItem {
                    id: 10,
                    document_id: 2,
                    sort_order: 0,
                    item_code: Some("1".to_string()),
                    description: "Monthly Retainer".to_string(),
                    quantity: dec!(1.00),
                    unit: "month".to_string(),
                    unit_price: dec!(6000.00),
                    discount_rate: dec!(0.00),
                    line_total: dec!(6000.00),
                }],
                appendix_title: None,
                appendix_image_data: None,
                hide_qty_price: false,
                target_completion_date: None,
                is_locked: false,
                manday_table_mode: false,
                discount_label: None,
                prepared_for: None,
                prepared_by: None,
                recurring_schedule_id: None,
                settled_by_mandays: false,
            };
            let nq_out = dal.config.vault_root.join(format!("out_non_quote_{}.docx", non_quote_type));
            crate::docx_engine::DocxTemplateEngine::render_document(
                &legacy_tpl_path,
                &nq_out,
                &company,
                &client,
                &nq_doc,
                "YYYY-MM-DD",
                "always_2dp",
                "HKD",
            )
            .expect("render non-quotation");
            let mut nq_xml = String::new();
            zip::ZipArchive::new(std::fs::File::open(&nq_out).unwrap())
                .unwrap()
                .by_name("word/document.xml")
                .unwrap()
                .read_to_string(&mut nq_xml)
                .unwrap();
            let tbls: Vec<_> = tbl_re.find_iter(&nq_xml).collect();
            let t2_rows: Vec<String> = tr_re
                .find_iter(tbls[2].as_str())
                .map(|m| m.as_str().to_string())
                .collect();
            assert!(
                t2_rows.len() > 10,
                "{} must NOT run quotation row stripping on Legacy fixture (got {} rows)",
                non_quote_type,
                t2_rows.len()
            );
            if non_quote_type == "Receipt" {
                assert!(
                    nq_xml[tbls[2].end()..tbls[3].start()].contains(r#"w:type="page""#),
                    "Receipt must NOT strip page breaks before Remarks"
                );
            } else {
                assert!(
                    nq_xml.contains("Standard invoice terms."),
                    "Invoice with custom terms must preserve Remarks text"
                );
                assert!(
                    !nq_xml.contains(r#"w:type="page""#),
                    "Invoice without appendix must strip hardcoded page breaks before Remarks"
                );

                let inv_tc = tpls
                    .iter()
                    .find(|t| t.file_name == "Starter_Invoice_TC.docx")
                    .expect("Starter_Invoice_TC.docx");

                // a. Custom customer-facing Invoice notes must remain visible with 7 Job Details blank rows intact and no page break
                let custom_inv_doc = Document {
                    terms_conditions: None,
                    notes: Some("Customer PO# 88901 - Net 30".to_string()),
                    ..nq_doc.clone()
                };
                let inv_tc_out = dal.config.vault_root.join("out_starter_invoice_tc.docx");
                crate::docx_engine::DocxTemplateEngine::render_document(
                    std::path::Path::new(&inv_tc.file_path),
                    &inv_tc_out,
                    &company,
                    &client,
                    &custom_inv_doc,
                    "YYYY-MM-DD",
                    "always_2dp",
                    "HKD",
                )
                .expect("render Starter_Invoice_TC.docx");
                let mut inv_tc_xml = String::new();
                zip::ZipArchive::new(std::fs::File::open(&inv_tc_out).unwrap())
                    .unwrap()
                    .by_name("word/document.xml")
                    .unwrap()
                    .read_to_string(&mut inv_tc_xml)
                    .unwrap();
                let empty_rows = tr_re
                    .find_iter(&inv_tc_xml)
                    .filter(|m| tag_re.replace_all(m.as_str(), "").trim().is_empty())
                    .count();
                assert!(
                    empty_rows >= 7,
                    "Starter_Invoice_TC.docx blank rows must remain untouched (found {})",
                    empty_rows
                );
                assert!(
                    inv_tc_xml.contains("Customer PO# 88901 - Net 30")
                        && inv_tc_xml.contains("備註 Remarks")
                        && !inv_tc_xml.contains(r#"w:type="page""#),
                    "Starter_Invoice_TC.docx custom notes must render Remarks without page break"
                );

                // b. Auto-generated MA invoice remarks must be hidden and the empty Remarks table omitted
                let ma_inv_doc = Document {
                    terms_conditions: Some("Recurring Maintenance & Retainer".to_string()),
                    notes: Some("Generated from recurring schedule: GLDP (Portal)".to_string()),
                    recurring_schedule_id: Some(5),
                    ..nq_doc.clone()
                };
                let inv_ma_out = dal.config.vault_root.join("out_ma_starter_invoice_tc.docx");
                crate::docx_engine::DocxTemplateEngine::render_document(
                    std::path::Path::new(&inv_tc.file_path),
                    &inv_ma_out,
                    &company,
                    &client,
                    &ma_inv_doc,
                    "YYYY-MM-DD",
                    "always_2dp",
                    "HKD",
                )
                .expect("render MA Starter_Invoice_TC.docx");
                let mut inv_ma_xml = String::new();
                zip::ZipArchive::new(std::fs::File::open(&inv_ma_out).unwrap())
                    .unwrap()
                    .by_name("word/document.xml")
                    .unwrap()
                    .read_to_string(&mut inv_ma_xml)
                    .unwrap();
                let ma_empty_rows = tr_re
                    .find_iter(&inv_ma_xml)
                    .filter(|m| tag_re.replace_all(m.as_str(), "").trim().is_empty())
                    .count();
                assert!(ma_empty_rows >= 7, "MA invoice blank Job Details rows must stay intact");
                assert!(
                    !inv_ma_xml.contains("Generated from recurring schedule")
                        && !inv_ma_xml.contains("Recurring Maintenance &amp; Retainer")
                        && !inv_ma_xml.contains("備註 Remarks")
                        && !inv_ma_xml.contains(r#"w:type="page""#),
                    "MA invoice must hide internal remarks, omit empty Remarks table, and strip page break"
                );
                assert!(
                    inv_ma_xml.contains("Monthly Retainer") && inv_ma_xml.contains("6,000.00"),
                    "MA invoice must keep items and total"
                );
            }
        }

        // 6. Custom Quotation template where ONLY final total row is labeled "折後總計 Net Total"
        let custom_net_total_path = dal.config.vault_root.join("Custom_NetTotal_Quotation.dotx");
        {
            let mut src_zip = zip::ZipArchive::new(std::fs::File::open(&tpl_en.file_path).unwrap()).unwrap();
            let mut dst_zip = zip::ZipWriter::new(std::fs::File::create(&custom_net_total_path).unwrap());
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            for i in 0..src_zip.len() {
                let mut entry = src_zip.by_index(i).unwrap();
                let name = entry.name().unwrap().to_string();
                let mut buf = Vec::new();
                entry.read_to_end(&mut buf).unwrap();
                if name == "word/document.xml" {
                    let mut xml = crate::docx_engine::DocxTemplateEngine::coalesce_split_tags(
                        &String::from_utf8_lossy(&buf),
                    );
                    let total_pos = xml.rfind("Total ").expect("final Total row");
                    xml.replace_range(total_pos..total_pos + "Total ".len(), "折後總計 Net Total ");
                    buf = xml.into_bytes();
                }
                dst_zip.start_file(&name, opts).unwrap();
                dst_zip.write_all(&buf).unwrap();
            }
            dst_zip.finish().unwrap();
        }

        let (_, rows_nt_zero, _) = render_and_inspect(
            &custom_net_total_path,
            "custom_net_total_zero_disc",
            false,
            false,
            dec!(0.00),
            None,
        );
        assert_eq!(rows_nt_zero.len(), 4, "expected 4 rows, got {:?}", rows_nt_zero);
        assert!(
            rows_nt_zero[3].contains("折後總計 Net Total") && rows_nt_zero[3].contains("12,000.00"),
            "sole Net Total {{GrandTotal}} row must be preserved: {:?}",
            rows_nt_zero
        );

        let (_, rows_nt_disc, _) = render_and_inspect(
            &custom_net_total_path,
            "custom_net_total_with_disc",
            false,
            false,
            dec!(1200.00),
            None,
        );
        assert_eq!(rows_nt_disc.len(), 6, "expected 6 rows, got {:?}", rows_nt_disc);
        assert!(
            rows_nt_disc[5].contains("折後總計 Net Total") && rows_nt_disc[5].contains("10,800.00"),
            "sole Net Total {{GrandTotal}} row with discount must be preserved: {:?}",
            rows_nt_disc
        );

        // 7. Mixed text+pageBreak paragraph preservation and nested <w:tbl> inside item cell
        let custom_mixed_path = dal.config.vault_root.join("Mixed_PageBreak_And_NestedTbl.dotx");
        {
            let mut src_zip = zip::ZipArchive::new(std::fs::File::open(&tpl_en.file_path).unwrap()).unwrap();
            let mut dst_zip = zip::ZipWriter::new(std::fs::File::create(&custom_mixed_path).unwrap());
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            for i in 0..src_zip.len() {
                let mut entry = src_zip.by_index(i).unwrap();
                let name = entry.name().unwrap().to_string();
                let mut buf = Vec::new();
                entry.read_to_end(&mut buf).unwrap();
                if name == "word/document.xml" {
                    let mut xml = crate::docx_engine::DocxTemplateEngine::coalesce_split_tags(
                        &String::from_utf8_lossy(&buf),
                    );
                    let rem_tbl_start = tbl_re
                        .find_iter(&xml)
                        .find(|m| {
                            m.as_str().contains("{{TermsConditions}}")
                                || m.as_str().contains("{{Notes}}")
                        })
                        .expect("Remarks table")
                        .start();
                    xml.insert_str(
                        rem_tbl_start,
                        r#"<w:p><w:pPr><w:pageBreakBefore/></w:pPr><w:r><w:t>Note above remarks</w:t><w:br w:type="page"/></w:r></w:p><w:p><w:bookmarkStart w:id="0" w:name="KeepMe"/><w:bookmarkEnd w:id="0"/><w:r><w:br w:type="page"/></w:r></w:p>"#,
                    );
                    let desc_end = xml
                        .find("Description")
                        .and_then(|p| xml[p..].find("</w:tc>").map(|r| p + r))
                        .expect("header description cell end");
                    xml.insert_str(
                        desc_end,
                        r#"<w:tbl><w:tr><w:tc><w:p><w:r><w:t>InnerNestedCell</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
                    );
                    buf = xml.into_bytes();
                }
                dst_zip.start_file(&name, opts).unwrap();
                dst_zip.write_all(&buf).unwrap();
            }
            dst_zip.finish().unwrap();
        }

        let mixed_doc = Document {
            id: 3,
            client_id: client.id,
            doc_type: "Quotation".to_string(),
            doc_number: "Q#2026-00003".to_string(),
            base_number: "Q#2026-00003".to_string(),
            variant_tag: String::new(),
            revision_parent_id: None,
            is_latest_revision: true,
            reference: Some("Nested & Mixed".to_string()),
            parent_id: None,
            issue_date: "2026-12-18".to_string(),
            due_date: None,
            currency: "HKD".to_string(),
            subtotal: dec!(12000.00),
            discount_amount: dec!(0.00),
            total_amount: dec!(12000.00),
            paid_amount: dec!(0.00),
            status: "Draft".to_string(),
            terms_conditions: Some("Payment Terms: Net 30.".to_string()),
            notes: None,
            docx_path: None,
            pdf_path: None,
            items: vec![DocumentItem {
                id: 11,
                document_id: 3,
                sort_order: 0,
                item_code: Some("1".to_string()),
                description: "Core Module".to_string(),
                quantity: dec!(1.00),
                unit: "lot".to_string(),
                unit_price: dec!(12000.00),
                discount_rate: dec!(0.00),
                line_total: dec!(12000.00),
            }],
            appendix_title: None,
            appendix_image_data: None,
            hide_qty_price: false,
            target_completion_date: None,
            is_locked: false,
            manday_table_mode: false,
            discount_label: None,
            prepared_for: None,
            prepared_by: None,
            recurring_schedule_id: None,
            settled_by_mandays: false,
        };
        let mixed_out = dal.config.vault_root.join("out_mixed_nested.docx");
        crate::docx_engine::DocxTemplateEngine::render_document(
            &custom_mixed_path,
            &mixed_out,
            &company,
            &client,
            &mixed_doc,
            "YYYY-MM-DD",
            "always_2dp",
            "HKD",
        )
        .expect("render mixed/nested quotation");
        let mut mixed_xml = String::new();
        zip::ZipArchive::new(std::fs::File::open(&mixed_out).unwrap())
            .unwrap()
            .by_name("word/document.xml")
            .unwrap()
            .read_to_string(&mut mixed_xml)
            .unwrap();
        assert!(mixed_xml.contains("InnerNestedCell"), "nested table content must be preserved");
        assert!(mixed_xml.contains("Note above remarks"), "mixed paragraph text must survive page-break strip");
        assert!(mixed_xml.contains(r#"w:name="KeepMe""#), "bookmarkStart structural paragraph must survive page-break strip");
        assert!(!mixed_xml.contains(r#"w:type="page""#), "explicit page break must be stripped when appendix is None");
        assert!(!mixed_xml.contains("w:pageBreakBefore"), "pageBreakBefore must be stripped when appendix is None");
        assert!(mixed_xml.contains("12,000.00"), "final total must remain intact");

        // 8. Custom Invoice template with static text inside the Remarks table must NOT be deleted when notes are empty
        let inv_tc_tpl = tpls
            .iter()
            .find(|t| t.file_name == "Starter_Invoice_TC.docx")
            .expect("Starter_Invoice_TC.docx");
        let custom_static_rem_path = dal.config.vault_root.join("Custom_Static_Remarks_Invoice.docx");
        {
            let mut src_zip = zip::ZipArchive::new(std::fs::File::open(&inv_tc_tpl.file_path).unwrap()).unwrap();
            let mut dst_zip = zip::ZipWriter::new(std::fs::File::create(&custom_static_rem_path).unwrap());
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            for i in 0..src_zip.len() {
                let mut entry = src_zip.by_index(i).unwrap();
                let name = entry.name().unwrap().to_string();
                let mut buf = Vec::new();
                entry.read_to_end(&mut buf).unwrap();
                if name == "word/document.xml" {
                    let mut xml = crate::docx_engine::DocxTemplateEngine::coalesce_split_tags(
                        &String::from_utf8_lossy(&buf),
                    );
                    let rem_tbl_end = tbl_re
                        .find_iter(&xml)
                        .find(|m| m.as_str().contains("{{Notes}}"))
                        .expect("Invoice Remarks table")
                        .end();
                    xml.insert_str(
                        rem_tbl_end - "</w:tbl>".len(),
                        r#"<w:tr><w:tc><w:p><w:r><w:t>Static Bank Account: 000-000-000</w:t></w:r></w:p></w:tc></w:tr>"#,
                    );
                    buf = xml.into_bytes();
                }
                dst_zip.start_file(&name, opts).unwrap();
                dst_zip.write_all(&buf).unwrap();
            }
            dst_zip.finish().unwrap();
        }
        let empty_notes_inv = Document {
            id: 4,
            client_id: client.id,
            doc_type: "Invoice".to_string(),
            doc_number: "INV#2026-0004".to_string(),
            base_number: "INV#2026-0004".to_string(),
            variant_tag: String::new(),
            revision_parent_id: None,
            is_latest_revision: true,
            reference: None,
            parent_id: None,
            issue_date: "2026-12-28".to_string(),
            due_date: Some("2027-01-27".to_string()),
            currency: "HKD".to_string(),
            subtotal: dec!(6000.00),
            discount_amount: dec!(0.00),
            total_amount: dec!(6000.00),
            paid_amount: dec!(0.00),
            status: "Draft".to_string(),
            terms_conditions: None,
            notes: None,
            docx_path: None,
            pdf_path: None,
            items: mixed_doc.items.clone(),
            appendix_title: None,
            appendix_image_data: None,
            hide_qty_price: false,
            target_completion_date: None,
            is_locked: false,
            manday_table_mode: false,
            discount_label: None,
            prepared_for: None,
            prepared_by: None,
            recurring_schedule_id: None,
            settled_by_mandays: false,
        };
        let static_inv_out = dal.config.vault_root.join("out_static_remarks_inv.docx");
        crate::docx_engine::DocxTemplateEngine::render_document(
            &custom_static_rem_path,
            &static_inv_out,
            &company,
            &client,
            &empty_notes_inv,
            "YYYY-MM-DD",
            "always_2dp",
            "HKD",
        )
        .expect("render static remarks invoice");
        let mut static_inv_xml = String::new();
        zip::ZipArchive::new(std::fs::File::open(&static_inv_out).unwrap())
            .unwrap()
            .by_name("word/document.xml")
            .unwrap()
            .read_to_string(&mut static_inv_xml)
            .unwrap();
        assert!(
            static_inv_xml.contains("Static Bank Account: 000-000-000"),
            "Custom static text inside Remarks table must be preserved"
        );
        assert!(
            !static_inv_xml.contains("{{Notes}}"),
            "{{Notes}} placeholder must still be cleared"
        );

        // 9. Receipt internal auto-payment remark string must be filtered
        let rec_internal_doc = Document {
            id: 5,
            doc_type: "Receipt".to_string(),
            doc_number: "REC#2026-0005".to_string(),
            base_number: "REC#2026-0005".to_string(),
            terms_conditions: None,
            notes: Some("Recorded on status Paid".to_string()),
            ..empty_notes_inv.clone()
        };
        let rec_internal_out = dal.config.vault_root.join("out_receipt_internal_note.docx");
        crate::docx_engine::DocxTemplateEngine::render_document(
            &legacy_tpl_path,
            &rec_internal_out,
            &company,
            &client,
            &rec_internal_doc,
            "YYYY-MM-DD",
            "always_2dp",
            "HKD",
        )
        .expect("render receipt with internal note");
        let mut rec_internal_xml = String::new();
        zip::ZipArchive::new(std::fs::File::open(&rec_internal_out).unwrap())
            .unwrap()
            .by_name("word/document.xml")
            .unwrap()
            .read_to_string(&mut rec_internal_xml)
            .unwrap();
        assert!(
            !rec_internal_xml.contains("Recorded on status Paid"),
            "Internal auto-payment remark must be stripped on Receipt"
        );

        // 10. Split-run & slash-separated bilingual Remarks heading on an empty Invoice must still be removed
        let custom_split_rem_path = dal.config.vault_root.join("Custom_Split_Run_Remarks_Invoice.docx");
        {
            let mut src_zip = zip::ZipArchive::new(std::fs::File::open(&inv_tc_tpl.file_path).unwrap()).unwrap();
            let mut dst_zip = zip::ZipWriter::new(std::fs::File::create(&custom_split_rem_path).unwrap());
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            for i in 0..src_zip.len() {
                let mut entry = src_zip.by_index(i).unwrap();
                let name = entry.name().unwrap().to_string();
                let mut buf = Vec::new();
                entry.read_to_end(&mut buf).unwrap();
                if name == "word/document.xml" {
                    let xml = crate::docx_engine::DocxTemplateEngine::coalesce_split_tags(
                        &String::from_utf8_lossy(&buf),
                    );
                    assert!(
                        xml.contains("備註 Remarks"),
                        "Expected '備註 Remarks' heading in Starter_Invoice_TC.docx"
                    );
                    let updated = xml.replacen(
                        "備註 Remarks",
                        "備</w:t></w:r><w:r><w:t>註 / </w:t></w:r><w:r><w:t>Rem</w:t></w:r><w:r><w:t>arks:",
                        1,
                    );
                    buf = updated.into_bytes();
                }
                dst_zip.start_file(&name, opts).unwrap();
                dst_zip.write_all(&buf).unwrap();
            }
            dst_zip.finish().unwrap();
        }
        let split_inv_out = dal.config.vault_root.join("out_split_run_remarks_inv.docx");
        crate::docx_engine::DocxTemplateEngine::render_document(
            &custom_split_rem_path,
            &split_inv_out,
            &company,
            &client,
            &empty_notes_inv,
            "YYYY-MM-DD",
            "always_2dp",
            "HKD",
        )
        .expect("render split-run remarks invoice");
        let mut split_inv_xml = String::new();
        zip::ZipArchive::new(std::fs::File::open(&split_inv_out).unwrap())
            .unwrap()
            .by_name("word/document.xml")
            .unwrap()
            .read_to_string(&mut split_inv_xml)
            .unwrap();
        assert!(
            !split_inv_xml.contains("arks"),
            "Split-run bilingual Remarks table must be removed when empty"
        );
        assert!(
            !split_inv_xml.contains("備"),
            "Split-run Chinese Remarks heading must be removed when empty"
        );
        assert!(
            !split_inv_xml.contains("{{Notes}}"),
            "{{Notes}} placeholder must be removed"
        );
    }

    #[tokio::test]
    async fn test_update_document_metadata_recalculates_total_and_preserves_metadata_only() {
        let dal = setup_test_dal().await;
        let client = dal
            .create_client(
                CreateClientInput {
                    customer_no: Some("049".to_string()),
                    company_name: "Northwind Credit Test Ltd".to_string(),
                    contact_person: None,
                    email: None,
                    phone: None,
                    billing_address: None,
                    is_visible: Some(true),
                    status: Some("Active".to_string()),
                    notes: None,
                    projects: None,
                    case_pattern: None,
                    payment_term: None,
                    external_source: None,
                    external_id: None,
                },
                ActorSource::Gui,
            )
            .await
            .unwrap();

        // 1. Replace items on a $3,000.00 invoice with items summing to $0.00 (2500 + 500 + (-3000))
        let inv1 = dal
            .create_document(
                CreateDocumentInput {
                    client_id: client.id,
                    doc_type: "Invoice".to_string(),
                    issue_date: "2026-12-29".to_string(),
                    currency: Some("HKD".to_string()),
                    discount_amount: Some(dec!(0.00)),
                    items: vec![DocumentItemInput {
                        item_code: None,
                        description: "Original Service".to_string(),
                        quantity: dec!(1.00),
                        unit: "lot".to_string(),
                        unit_price: dec!(3000.00),
                        discount_rate: dec!(0.00),
                    }],
                    ..Default::default()
                },
                ActorSource::Cli,
            )
            .await
            .unwrap();
        assert_eq!(inv1.subtotal, dec!(3000.00));
        assert_eq!(inv1.total_amount, dec!(3000.00));

        let updated_zero = dal
            .update_document_metadata(
                inv1.id,
                UpdateDocumentMetadataInput {
                    issue_date: inv1.issue_date.clone(),
                    status: inv1.status.clone(),
                    total_amount: inv1.total_amount,
                    items: Some(vec![
                        DocumentItemInput {
                            item_code: None,
                            description: "Module A".to_string(),
                            quantity: dec!(1.00),
                            unit: "lot".to_string(),
                            unit_price: dec!(2500.00),
                            discount_rate: dec!(0.00),
                        },
                        DocumentItemInput {
                            item_code: None,
                            description: "Module B".to_string(),
                            quantity: dec!(1.00),
                            unit: "lot".to_string(),
                            unit_price: dec!(500.00),
                            discount_rate: dec!(0.00),
                        },
                        DocumentItemInput {
                            item_code: None,
                            description: "Credit Offset".to_string(),
                            quantity: dec!(1.00),
                            unit: "lot".to_string(),
                            unit_price: dec!(-3000.00),
                            discount_rate: dec!(0.00),
                        },
                    ]),
                    ..Default::default()
                },
                ActorSource::Cli,
            )
            .await
            .unwrap();
        assert_eq!(updated_zero.subtotal, dec!(0.00));
        assert_eq!(updated_zero.total_amount, dec!(0.00));

        // 2. Update discount_amount without changing items -> total_amount updates accordingly
        let inv2 = dal
            .create_document(
                CreateDocumentInput {
                    client_id: client.id,
                    doc_type: "Invoice".to_string(),
                    issue_date: "2026-12-29".to_string(),
                    currency: Some("HKD".to_string()),
                    discount_amount: Some(dec!(0.00)),
                    items: vec![DocumentItemInput {
                        item_code: None,
                        description: "Consulting".to_string(),
                        quantity: dec!(1.00),
                        unit: "lot".to_string(),
                        unit_price: dec!(3000.00),
                        discount_rate: dec!(0.00),
                    }],
                    ..Default::default()
                },
                ActorSource::Cli,
            )
            .await
            .unwrap();
        let updated_disc = dal
            .update_document_metadata(
                inv2.id,
                UpdateDocumentMetadataInput {
                    issue_date: inv2.issue_date.clone(),
                    status: inv2.status.clone(),
                    total_amount: inv2.total_amount,
                    discount_amount: Some(dec!(450.00)),
                    items: None,
                    ..Default::default()
                },
                ActorSource::Cli,
            )
            .await
            .unwrap();
        assert_eq!(updated_disc.subtotal, dec!(3000.00));
        assert_eq!(updated_disc.discount_amount, dec!(450.00));
        assert_eq!(updated_disc.total_amount, dec!(2550.00));

        // 3. Update only metadata (notes/reference/status) without touching items or discount -> total_amount preserved
        let updated_meta = dal
            .update_document_metadata(
                inv2.id,
                UpdateDocumentMetadataInput {
                    issue_date: updated_disc.issue_date.clone(),
                    status: "Sent".to_string(),
                    total_amount: updated_disc.total_amount,
                    reference: Some("PO-999".to_string()),
                    notes: Some("Metadata only update".to_string()),
                    discount_amount: None,
                    items: None,
                    ..Default::default()
                },
                ActorSource::Cli,
            )
            .await
            .unwrap();
        assert_eq!(updated_meta.status, "Sent");
        assert_eq!(updated_meta.reference.as_deref(), Some("PO-999"));
        assert_eq!(updated_meta.total_amount, dec!(2550.00));

        // 4. Partly-paid invoice: lowering items preserves real partial payments and auto-promotes to Paid once covered
        let inv_part = dal
            .create_document(
                CreateDocumentInput {
                    client_id: client.id,
                    doc_type: "Invoice".to_string(),
                    issue_date: "2026-12-29".to_string(),
                    currency: Some("HKD".to_string()),
                    discount_amount: Some(dec!(0.00)),
                    items: vec![DocumentItemInput {
                        item_code: None,
                        description: "Implementation".to_string(),
                        quantity: dec!(1.00),
                        unit: "lot".to_string(),
                        unit_price: dec!(3000.00),
                        discount_rate: dec!(0.00),
                    }],
                    ..Default::default()
                },
                ActorSource::Cli,
            )
            .await
            .unwrap();
        dal.record_payment(
            inv_part.id,
            RecordPaymentInput {
                payment_date: "2026-12-29".to_string(),
                amount: dec!(1000.00),
                bank_charge: None,
                net_amount: None,
                payment_method: "FPS".to_string(),
                reference_no: Some("FPS-PART-1".to_string()),
                notes: Some("Partial deposit".to_string()),
                generate_receipt: false,
            },
            ActorSource::Cli,
        )
        .await
        .unwrap();

        // Lower total to 2000.00 -> still Sent, 1000.00 payment preserved
        let part_after_2k = dal
            .update_document_metadata(
                inv_part.id,
                UpdateDocumentMetadataInput {
                    issue_date: inv_part.issue_date.clone(),
                    status: "Sent".to_string(),
                    total_amount: inv_part.total_amount,
                    items: Some(vec![DocumentItemInput {
                        item_code: None,
                        description: "Implementation (reduced)".to_string(),
                        quantity: dec!(1.00),
                        unit: "lot".to_string(),
                        unit_price: dec!(2000.00),
                        discount_rate: dec!(0.00),
                    }]),
                    ..Default::default()
                },
                ActorSource::Cli,
            )
            .await
            .unwrap();
        assert_eq!(part_after_2k.total_amount, dec!(2000.00));
        assert_eq!(part_after_2k.paid_amount, dec!(1000.00));
        assert_eq!(part_after_2k.status, "Sent");
        assert_eq!(dal.list_document_payments(inv_part.id).await.unwrap().len(), 1);

        // Lower total to 1000.00 -> payment now covers total, auto-promoted to Paid
        let part_after_1k = dal
            .update_document_metadata(
                inv_part.id,
                UpdateDocumentMetadataInput {
                    issue_date: inv_part.issue_date.clone(),
                    status: "Sent".to_string(),
                    total_amount: part_after_2k.total_amount,
                    items: Some(vec![DocumentItemInput {
                        item_code: None,
                        description: "Implementation (final)".to_string(),
                        quantity: dec!(1.00),
                        unit: "lot".to_string(),
                        unit_price: dec!(1000.00),
                        discount_rate: dec!(0.00),
                    }]),
                    ..Default::default()
                },
                ActorSource::Cli,
            )
            .await
            .unwrap();
        assert_eq!(part_after_1k.total_amount, dec!(1000.00));
        assert_eq!(part_after_1k.paid_amount, dec!(1000.00));
        assert_eq!(part_after_1k.status, "Paid");
        assert_eq!(dal.list_document_payments(inv_part.id).await.unwrap().len(), 1);

        // 5. Auto-recorded status-Paid shortfall payment must use canonical code "bank_or_cheque"
        let inv2_paid = dal
            .update_document_metadata(
                inv2.id,
                UpdateDocumentMetadataInput {
                    issue_date: updated_meta.issue_date.clone(),
                    status: "Paid".to_string(),
                    total_amount: updated_meta.total_amount,
                    reference: updated_meta.reference.clone(),
                    notes: updated_meta.notes.clone(),
                    discount_amount: None,
                    items: None,
                    ..Default::default()
                },
                ActorSource::Cli,
            )
            .await
            .unwrap();
        assert_eq!(inv2_paid.status, "Paid");
        let inv2_pmts = dal.list_document_payments(inv2.id).await.unwrap();
        assert_eq!(inv2_pmts.len(), 1);
        assert_eq!(inv2_pmts[0].amount, dec!(2550.00));
        assert_eq!(inv2_pmts[0].payment_method, "bank_or_cheque");
    }

    #[test]
    fn test_resolve_client_folder_strips_trailing_parenthetical_project_notes() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "ec_folder_test_{}_{}",
            std::process::id(),
            nonce
        ));
        std::fs::create_dir_all(root.join("049.Northwind (PortalApp)")).unwrap();
        std::fs::create_dir_all(root.join("003.Contoso")).unwrap();
        std::fs::create_dir_all(root.join("Acme (ProjectX)")).unwrap();
        std::fs::create_dir_all(root.join("ABC Technology (HK)")).unwrap();
        std::fs::create_dir_all(root.join("MultiCorp (ProjA)")).unwrap();
        std::fs::create_dir_all(root.join("MultiCorp (ProjB)")).unwrap();

        let make_client = |customer_no: Option<&str>, company_name: &str| Client {
            id: 1,
            customer_no: customer_no.map(|s| s.to_string()),
            customer_code: None,
            company_name: company_name.to_string(),
            contact_person: None,
            email: None,
            phone: None,
            billing_address: None,
            is_visible: true,
            status: "Active".to_string(),
            notes: None,
            projects: vec![],
            case_pattern: None,
            payment_term: None,
            external_source: None,
            external_id: None,
        };

        let root_str = root.to_string_lossy();

        // 1. "049.Northwind (PortalApp)" -> directory preserved, short name "Northwind"
        let (dir49, short49) = crate::repositories::resolve_client_folder(
            &root_str,
            &make_client(Some("049"), "Northwind Tech Limited"),
        );
        assert_eq!(dir49, root.join("049.Northwind (PortalApp)"));
        assert_eq!(short49, "Northwind");

        // 2. "003.Contoso" -> short name "Contoso"
        let (dir03, short03) = crate::repositories::resolve_client_folder(
            &root_str,
            &make_client(Some("003"), "Contoso Holdings"),
        );
        assert_eq!(dir03, root.join("003.Contoso"));
        assert_eq!(short03, "Contoso");

        // 3. No customer_no, matching "Acme (ProjectX)" via exact or base name -> dir preserved, short name "Acme"
        let (dir_acme_exact, short_acme_exact) = crate::repositories::resolve_client_folder(
            &root_str,
            &make_client(None, "Acme (ProjectX)"),
        );
        assert_eq!(dir_acme_exact, root.join("Acme (ProjectX)"));
        assert_eq!(short_acme_exact, "Acme");

        let (dir_acme_base, short_acme_base) = crate::repositories::resolve_client_folder(
            &root_str,
            &make_client(None, "Acme"),
        );
        assert_eq!(dir_acme_base, root.join("Acme (ProjectX)"));
        assert_eq!(short_acme_base, "Acme");

        // 4. Non-trailing parentheses, plain name, and parens-only name -> unchanged
        let (_, short_plain) = crate::repositories::resolve_client_folder(
            &root_str,
            &make_client(None, "Harbour Tech Ltd"),
        );
        assert_eq!(short_plain, "Harbour Tech Ltd");

        let (_, short_mid) = crate::repositories::resolve_client_folder(
            &root_str,
            &make_client(None, "Harbour (HK) Ltd"),
        );
        assert_eq!(short_mid, "Harbour (HK) Ltd");

        let (_, short_only_parens) = crate::repositories::resolve_client_folder(
            &root_str,
            &make_client(None, "(OnlyParens)"),
        );
        assert_eq!(short_only_parens, "(OnlyParens)");

        // 5. Cross-client isolation: "ABC Technology (China)" must NOT match "ABC Technology (HK)"
        let (dir_abc_cn, short_abc_cn) = crate::repositories::resolve_client_folder(
            &root_str,
            &make_client(None, "ABC Technology (China)"),
        );
        assert_eq!(dir_abc_cn, root.join("ABC Technology (China)"));
        assert_eq!(short_abc_cn, "ABC Technology");

        // 6. Ambiguous base fallback: "MultiCorp" must NOT pick arbitrarily between (ProjA) and (ProjB)
        let (dir_multi, short_multi) = crate::repositories::resolve_client_folder(
            &root_str,
            &make_client(None, "MultiCorp"),
        );
        assert_eq!(dir_multi, root.join("MultiCorp"));
        assert_eq!(short_multi, "MultiCorp");

        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
fn encode_test_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = if chunk.len() > 1 { chunk[1] as usize } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as usize } else { 0 };
        out.push(TABLE[b0 >> 2] as char);
        out.push(TABLE[((b0 & 3) << 4) | (b1 >> 4)] as char);
        out.push(if chunk.len() > 1 { TABLE[((b1 & 15) << 2) | (b2 >> 6)] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[b2 & 63] as char } else { '=' });
    }
    out
}
