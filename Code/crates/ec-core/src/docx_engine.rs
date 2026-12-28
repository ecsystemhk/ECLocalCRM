use crate::error::{CrmError, CrmResult};
use crate::models::{Client, CompanyProfile, Document};
use regex::Regex;
use std::collections::{BTreeSet, HashMap};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::OnceLock;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const EMPTY_1X1_PNG_BYTES: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A,
    0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
    0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41,
    0x54, 0x08, 0xD7, 0x63, 0x60, 0x00, 0x02, 0x00,
    0x00, 0x05, 0x00, 0x01, 0xE2, 0x26, 0x05, 0x9B,
    0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44,
    0xAE, 0x42, 0x60, 0x82,
];

pub struct DocxTemplateEngine;

impl DocxTemplateEngine {
    /// Escapes special XML characters for safe insertion into `<w:t>` elements.
    pub fn xml_escape(input: &str) -> String {
        input
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&apos;")
    }

    /// Scans a `.dotx` or `.docx` package and extracts all `{{Tag}}` placeholders found.
    pub fn inspect_placeholders(template_path: impl AsRef<Path>) -> CrmResult<Vec<String>> {
        let file = File::open(template_path.as_ref())?;
        let mut archive = ZipArchive::new(file)
            .map_err(|e| CrmError::Validation(format!("Invalid docx/dotx archive: {}", e)))?;

        let mut tags = BTreeSet::new();
        let tag_re = Regex::new(r"\{\{[A-Za-z0-9_]+\}\}").unwrap();

        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| CrmError::Validation(e.to_string()))?;
            let name = entry
                .name()
                .map_err(|e| CrmError::Validation(e.to_string()))?
                .to_string();
            if name.starts_with("word/") && name.ends_with(".xml") {
                let mut xml = String::new();
                if entry.read_to_string(&mut xml).is_ok() {
                    let normalized = Self::coalesce_split_tags(&xml);
                    for mat in tag_re.find_iter(&normalized) {
                        tags.insert(mat.as_str().to_string());
                    }
                }
            }
        }
        Ok(tags.into_iter().collect())
    }

    /// Coalesces `{{...}}` placeholders that MS Word may have split across adjacent `<w:r><w:t>` runs.
    pub fn coalesce_split_tags(xml: &str) -> String {
        let split_re = Regex::new(r"\{\{((?:[^{}]|<[^>]+>)+)\}\}").unwrap();
        let strip_xml_re = Regex::new(r"<[^>]+>").unwrap();
        split_re
            .replace_all(xml, |caps: &regex::Captures| {
                let inner = &caps[1];
                if inner.contains('<') {
                    let clean_key = strip_xml_re.replace_all(inner, "");
                    format!("{{{{{}}}}}", clean_key.trim())
                } else {
                    caps[0].to_string()
                }
            })
            .to_string()
    }

    /// Renders a `.dotx` or `.docx` template into a target `.docx` file with full tag & line-item table expansion.
    pub fn render_document(
        template_path: impl AsRef<Path>,
        output_docx_path: impl AsRef<Path>,
        company: &CompanyProfile,
        client: &Client,
        doc: &Document,
        date_format: &str,
        amount_decimal_mode: &str,
        primary_currency: &str,
    ) -> CrmResult<()> {
        Self::render_document_with_extensions(
            template_path,
            output_docx_path,
            company,
            client,
            doc,
            date_format,
            amount_decimal_mode,
            primary_currency,
            None,
        )
    }

    pub fn render_document_with_extensions(
        template_path: impl AsRef<Path>,
        output_docx_path: impl AsRef<Path>,
        company: &CompanyProfile,
        client: &Client,
        doc: &Document,
        date_format: &str,
        amount_decimal_mode: &str,
        primary_currency: &str,
        _custom_ext: Option<&crate::custom_extensions::CustomExtensionsConfig>,
    ) -> CrmResult<()> {
        let template_file = File::open(template_path.as_ref())?;
        let mut archive = ZipArchive::new(template_file)
            .map_err(|e| CrmError::Validation(format!("Invalid template zip: {}", e)))?;

        if let Some(parent) = output_docx_path.as_ref().parent() {
            std::fs::create_dir_all(parent)?;
        }

        let mut scalar_map = HashMap::new();
        scalar_map.insert("{{CompanyName}}", company.company_name_en.clone());
        scalar_map.insert("{{CompanyNameTC}}", company.company_name_tc.clone());
        scalar_map.insert("{{CompanyBR}}", company.br_number.clone());
        scalar_map.insert("{{CompanyEmail}}", company.email.clone());
        scalar_map.insert("{{CompanyPhone}}", company.phone.clone());
        scalar_map.insert("{{CompanyAddress}}", company.address_en.clone());
        scalar_map.insert("{{CompanyAddressTC}}", company.address_tc.clone());
        scalar_map.insert("{{BankName}}", company.bank_name.clone());
        scalar_map.insert("{{BankAccountNo}}", company.bank_account_no.clone());
        scalar_map.insert("{{BankAccountName}}", company.bank_account_name.clone());
        scalar_map.insert("{{FpsId}}", company.fps_id.clone());
        scalar_map.insert(
            "{{PaymentInstructions}}",
            company.payment_instructions_en.clone(),
        );
        scalar_map.insert(
            "{{PaymentInstructionsTC}}",
            company.payment_instructions_tc.clone(),
        );
        scalar_map.insert(
            "{{PaymentNotes}}",
            company.payment_instructions_en.clone(),
        );
        scalar_map.insert(
            "{{PaymentNotesTC}}",
            company.payment_instructions_tc.clone(),
        );

        scalar_map.insert(
            "{{CustomerNo}}",
            client.customer_no.clone().unwrap_or_else(|| "-".to_string()),
        );
        scalar_map.insert("{{ClientName}}", client.company_name.clone());
        scalar_map.insert(
            "{{ContactPerson}}",
            client.contact_person.clone().unwrap_or_default(),
        );
        scalar_map.insert(
            "{{ClientEmail}}",
            client.email.clone().unwrap_or_default(),
        );
        scalar_map.insert(
            "{{ClientPhone}}",
            client.phone.clone().unwrap_or_default(),
        );
        scalar_map.insert(
            "{{BillingAddress}}",
            client.billing_address.clone().unwrap_or_default(),
        );

        scalar_map.insert("{{DocType}}", doc.doc_type.clone());
        let _ = _custom_ext;
        scalar_map.insert("{{DocNumber}}", doc.doc_number.clone());
        scalar_map.insert("{{BaseNumber}}", doc.base_number.clone());
        scalar_map.insert("{{RevisionTag}}", doc.variant_tag.clone());
        scalar_map.insert(
            "{{Reference}}",
            doc.reference.clone().unwrap_or_default(),
        );
        scalar_map.insert(
            "{{IssueDate}}",
            Self::format_date_str(&doc.issue_date, date_format),
        );
        scalar_map.insert(
            "{{DueDate}}",
            doc.due_date
                .as_deref()
                .map(|d| Self::format_date_str(d, date_format))
                .unwrap_or_default(),
        );
        scalar_map.insert(
            "{{PaymentTerm}}",
            client
                .payment_term
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(crate::models::format_payment_term_label)
                .unwrap_or_default(),
        );
        let effective_currency = if primary_currency.trim().is_empty() {
            doc.currency.as_str()
        } else {
            primary_currency.trim()
        };
        scalar_map.insert("{{Currency}}", effective_currency.to_string());

        let amount_due = (doc.total_amount - doc.paid_amount).round_dp(2);
        scalar_map.insert("{{Subtotal}}", Self::format_money(doc.subtotal, amount_decimal_mode));
        scalar_map.insert("{{Discount}}", Self::format_money(doc.discount_amount, amount_decimal_mode));
        scalar_map.insert("{{GrandTotal}}", Self::format_money(doc.total_amount, amount_decimal_mode));
        scalar_map.insert("{{PaidAmount}}", Self::format_money(doc.paid_amount, amount_decimal_mode));
        scalar_map.insert("{{AmountDue}}", Self::format_money(amount_due, amount_decimal_mode));
        scalar_map.insert("{{Notes}}", doc.notes.clone().unwrap_or_default());
        scalar_map.insert(
            "{{TermsConditions}}",
            doc.terms_conditions.clone().unwrap_or_default(),
        );

        let custom_logo_bytes: Option<Vec<u8>> = company
            .logo_path
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .and_then(|p| std::fs::read(p).ok());

        let appendix_img = doc
            .appendix_image_data
            .as_deref()
            .and_then(Self::decode_data_url_image);

        let out_file = File::create(output_docx_path.as_ref())?;
        let mut writer = ZipWriter::new(out_file);
        let options = SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);

        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| CrmError::Validation(e.to_string()))?;
            let name = entry
                .name()
                .map_err(|e| CrmError::Validation(e.to_string()))?
                .to_string();

            let mut buf = Vec::new();
            entry.read_to_end(&mut buf)?;

            if name == "[Content_Types].xml" {
                // Convert .dotx template content type to standard .docx document content type
                let mut xml = String::from_utf8_lossy(&buf).replace(
                    "application/vnd.openxmlformats-officedocument.wordprocessingml.template.main+xml",
                    "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
                );
                if appendix_img.is_some() || custom_logo_bytes.is_some() {
                    if !xml.contains("Extension=\"png\"") {
                        xml = xml.replace(
                            "</Types>",
                            "<Default Extension=\"png\" ContentType=\"image/png\"/></Types>",
                        );
                    }
                    if !xml.contains("Extension=\"jpg\"") {
                        xml = xml.replace(
                            "</Types>",
                            "<Default Extension=\"jpg\" ContentType=\"image/jpeg\"/></Types>",
                        );
                    }
                }
                writer
                    .start_file(&name, options)
                    .map_err(|e| CrmError::Validation(e.to_string()))?;
                writer.write_all(xml.as_bytes())?;
            } else if name == "word/_rels/document.xml.rels" {
                let mut xml = String::from_utf8_lossy(&buf).into_owned();
                if let Some((ref ext, _, _, _)) = appendix_img {
                    let rel = format!(
                        "<Relationship Id=\"rIdAppendixImg\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/appendix_image.{}\"/>",
                        ext
                    );
                    if !xml.contains("Id=\"rIdAppendixImg\"") {
                        xml = xml.replace("</Relationships>", &format!("{}</Relationships>", rel));
                    }
                }
                writer
                    .start_file(&name, options)
                    .map_err(|e| CrmError::Validation(e.to_string()))?;
                writer.write_all(xml.as_bytes())?;
            } else if name.starts_with("word/") && name.ends_with(".xml") {
                let raw_xml = String::from_utf8_lossy(&buf);
                let mut xml = Self::coalesce_split_tags(&raw_xml);

                // Place Due Date row right below Invoice Date in header table
                if name == "word/document.xml" {
                    xml = Self::reorder_due_date_after_issue_date(&xml);
                    xml = Self::apply_bill_to_contact_block(&xml, client);
                    xml = Self::apply_quotation_prepared_blocks(&xml, company, client, doc);
                    if doc.doc_type.eq_ignore_ascii_case("Quotation") && !doc.manday_table_mode {
                        xml = Self::clean_quotation_item_table_rows(&xml, doc);
                    }
                    if doc.doc_type.eq_ignore_ascii_case("Quotation")
                        || doc.doc_type.eq_ignore_ascii_case("Invoice")
                    {
                        xml = Self::sync_remarks_page_break(&xml, appendix_img.is_some());
                    }
                }

                // Optionally strip Quantity & Unit Price columns BEFORE expanding item rows (while {{ItemDescription}} is still present)
                if name == "word/document.xml" && (doc.hide_qty_price || doc.manday_table_mode) {
                    xml = Self::strip_qty_and_price_columns(&xml);
                }

                // Expand dynamic item rows (`<w:tr ...>...</w:tr>` containing `{{ItemDescription}}`)
                xml = Self::expand_item_rows(&xml, doc, amount_decimal_mode);

                // In Man-Day quotation table mode, rewrite column header & summary footer rows
                if name == "word/document.xml" && doc.manday_table_mode {
                    xml = Self::apply_manday_table_structure(
                        &xml,
                        doc,
                        effective_currency,
                        amount_decimal_mode,
                    );
                }

                // Format Remarks cell (`PAYMENT TERMS:` / `VALIDITY:` + deduplication) and auto-fit Appendix image on word/document.xml
                if name == "word/document.xml" {
                    let app_dims = appendix_img.as_ref().map(|(_, _, w, h)| (*w, *h));
                    xml = Self::apply_remarks_and_appendix(&xml, doc, app_dims);
                }

                // Replace scalar placeholders
                for (tag, val) in &scalar_map {
                    if xml.contains(tag) {
                        let is_multiline_tag = matches!(
                            *tag,
                            "{{Reference}}"
                                | "{{Notes}}"
                                | "{{TermsConditions}}"
                                | "{{PaymentNotes}}"
                                | "{{PaymentNotesTC}}"
                                | "{{PaymentInstructions}}"
                                | "{{PaymentInstructionsTC}}"
                        );
                        let replacement = if is_multiline_tag && val.contains('\n') {
                            val.replace("\r\n", "\n")
                                .split('\n')
                                .map(|line| Self::xml_escape(line))
                                .collect::<Vec<_>>()
                                .join("</w:t><w:br/><w:t xml:space=\"preserve\">")
                        } else {
                            Self::xml_escape(val)
                        };
                        xml = xml.replace(tag, &replacement);
                    }
                }

                writer
                    .start_file(&name, options)
                    .map_err(|e| CrmError::Validation(e.to_string()))?;
                writer.write_all(xml.as_bytes())?;
            } else if name == "word/media/image1.png"
                || name == "word/media/image1.jpg"
                || name == "word/media/image1.jpeg"
            {
                writer
                    .start_file(&name, options)
                    .map_err(|e| CrmError::Validation(e.to_string()))?;
                if let Some(ref logo) = custom_logo_bytes {
                    writer.write_all(logo)?;
                } else {
                    writer.write_all(EMPTY_1X1_PNG_BYTES)?;
                }
            } else {
                writer
                    .start_file(&name, options)
                    .map_err(|e| CrmError::Validation(e.to_string()))?;
                writer.write_all(&buf)?;
            }
        }

        if let Some((ref ext, ref img_bytes, _, _)) = appendix_img {
            let media_name = format!("word/media/appendix_image.{}", ext);
            writer
                .start_file(&media_name, options)
                .map_err(|e| CrmError::Validation(e.to_string()))?;
            writer.write_all(img_bytes)?;
        }

        writer
            .finish()
            .map_err(|e| CrmError::Validation(e.to_string()))?;
        Ok(())
    }

    fn expand_item_rows(xml: &str, doc: &Document, amount_decimal_mode: &str) -> String {
        let tr_re = Regex::new(r"(?s)<w:tr\b[^>]*>.*?</w:tr>").unwrap();
        tr_re
            .replace_all(xml, |caps: &regex::Captures| {
                let row_xml = &caps[0];
                if !row_xml.contains("{{ItemDescription}}") && !row_xml.contains("{{ItemIndex}}") {
                    return row_xml.to_string();
                }

                if doc.items.is_empty() {
                    return row_xml
                        .replace("{{ItemIndex}}", "")
                        .replace("{{ItemDescription}}", "-")
                        .replace("{{ItemQuantity}}", "")
                        .replace("{{ItemUnit}}", "")
                        .replace("{{ItemUnitPrice}}", "")
                        .replace("{{ItemDiscountRate}}", "")
                        .replace("{{ItemLineTotal}}", "");
                }

                let has_explicit_item_code = doc.items.iter().any(|it| {
                    it.item_code
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && *s != "-")
                        .is_some()
                });

                let mut expanded = String::new();
                for (idx, item) in doc.items.iter().enumerate() {
                    let explicit_code = item
                        .item_code
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty());
                    let (item_col_label, desc_text) = if let Some(code) = explicit_code {
                        (
                            if code == "-" { String::new() } else { code.to_string() },
                            item.description.clone(),
                        )
                    } else if let Some(rest) = item.description.trim_start().strip_prefix('[') {
                        if let Some(end_bracket) = rest.find(']') {
                            let tag = rest[..end_bracket].trim();
                            let after = rest[end_bracket + 1..].trim_start();
                            if !tag.is_empty() && !after.is_empty() {
                                (tag.to_string(), after.to_string())
                            } else {
                                ((idx + 1).to_string(), item.description.clone())
                            }
                        } else {
                            ((idx + 1).to_string(), item.description.clone())
                        }
                    } else if doc.manday_table_mode && has_explicit_item_code {
                        (String::new(), item.description.clone())
                    } else {
                        ((idx + 1).to_string(), item.description.clone())
                    };
                    let mut cloned = row_xml.to_string();
                    cloned = cloned.replace("{{ItemIndex}}", &Self::xml_escape(&item_col_label));
                    cloned = Self::replace_description_with_bold(&cloned, &desc_text);
                    cloned = cloned.replace(
                        "{{ItemQuantity}}",
                        &format!("{:.2}", item.quantity.round_dp(2)),
                    );
                    cloned = cloned.replace("{{ItemUnit}}", &Self::xml_escape(&item.unit));
                    cloned = cloned.replace(
                        "{{ItemUnitPrice}}",
                        &Self::format_money(item.unit_price, amount_decimal_mode),
                    );
                    cloned = cloned.replace(
                        "{{ItemDiscountRate}}",
                        &format!("{:.2}", item.discount_rate.round_dp(2)),
                    );
                    let last_col_text = if doc.manday_table_mode {
                        if item.quantity.is_zero() {
                            String::new()
                        } else {
                            Self::format_trimmed_decimal(item.quantity)
                        }
                    } else {
                        Self::format_money(item.line_total, amount_decimal_mode)
                    };
                    cloned = cloned.replace("{{ItemLineTotal}}", &last_col_text);
                    expanded.push_str(&cloned);
                }
                expanded
            })
            .to_string()
    }

    fn decode_data_url_image(data_url: &str) -> Option<(String, Vec<u8>, u32, u32)> {
        let trimmed = data_url.trim();
        let (ext, b64) = if let Some(rest) = trimmed.strip_prefix("data:image/png;base64,") {
            ("png".to_string(), rest)
        } else if let Some(rest) = trimmed.strip_prefix("data:image/jpeg;base64,") {
            ("jpg".to_string(), rest)
        } else if let Some(rest) = trimmed.strip_prefix("data:image/jpg;base64,") {
            ("jpg".to_string(), rest)
        } else {
            return None;
        };
        let bytes = Self::decode_base64(b64)?;
        if bytes.is_empty() {
            return None;
        }
        let (w, h) = Self::detect_image_dimensions(&bytes).unwrap_or((800, 450));
        Some((ext, bytes, w.max(1), h.max(1)))
    }

    pub fn decode_base64(input: &str) -> Option<Vec<u8>> {
        let mut out = Vec::with_capacity(input.len() * 3 / 4);
        let mut buf: u32 = 0;
        let mut bits: u8 = 0;
        for &b in input.as_bytes() {
            if b.is_ascii_whitespace() || b == b'=' {
                continue;
            }
            let val = match b {
                b'A'..=b'Z' => b - b'A',
                b'a'..=b'z' => b - b'a' + 26,
                b'0'..=b'9' => b - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return None,
            };
            buf = (buf << 6) | (val as u32);
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push(((buf >> bits) & 0xFF) as u8);
            }
        }
        Some(out)
    }

    fn detect_image_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
        // PNG header: 8-byte signature + IHDR chunk (width at 16..20, height at 20..24)
        if bytes.len() >= 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
            let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
            let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
            if w > 0 && h > 0 {
                return Some((w, h));
            }
        }
        // JPEG SOF0/SOF1/SOF2 marker scan
        if bytes.len() >= 4 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
            let mut i = 2;
            while i + 9 < bytes.len() {
                if bytes[i] != 0xFF {
                    i += 1;
                    continue;
                }
                let marker = bytes[i + 1];
                if marker == 0xD9 || marker == 0xDA {
                    break;
                }
                if marker == 0x00 || (0xD0..=0xD8).contains(&marker) {
                    i += 2;
                    continue;
                }
                let seg_len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
                if matches!(marker, 0xC0..=0xC3) && i + 9 <= bytes.len() {
                    let h = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
                    let w = u16::from_be_bytes([bytes[i + 7], bytes[i + 8]]) as u32;
                    if w > 0 && h > 0 {
                        return Some((w, h));
                    }
                }
                if seg_len < 2 {
                    break;
                }
                i += 2 + seg_len;
            }
        }
        None
    }

    fn format_trimmed_decimal(val: rust_decimal::Decimal) -> String {
        let s = format!("{:.2}", val.round_dp(2));
        if let Some((whole, frac)) = s.split_once('.') {
            let trimmed_frac = frac.trim_end_matches('0');
            if trimmed_frac.is_empty() {
                whole.to_string()
            } else {
                format!("{}.{}", whole, trimmed_frac)
            }
        } else {
            s
        }
    }

    fn render_inline_bold_runs(text: &str, default_bold: bool, sz: &str) -> String {
        let emit_run = |chunk: &str, bold: bool| -> String {
            let bold_xml = if bold { "<w:b/>" } else { "<w:b w:val=\"0\"/>" };
            format!(
                r#"<w:r><w:rPr>{bold_xml}<w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr><w:t xml:space="preserve">{escaped}</w:t></w:r>"#,
                bold_xml = bold_xml,
                sz = sz,
                escaped = Self::xml_escape(chunk),
            )
        };
        if !text.contains("**") {
            return emit_run(text, default_bold);
        }
        let mut parts: Vec<(&str, bool)> = Vec::new();
        let mut rest = text;
        let mut cur_bold = false;
        while let Some(idx) = rest.find("**") {
            let chunk = &rest[..idx];
            if !chunk.is_empty() {
                parts.push((chunk, default_bold || cur_bold));
            }
            cur_bold = !cur_bold;
            rest = &rest[idx + 2..];
        }
        if !rest.is_empty() {
            parts.push((rest, default_bold || cur_bold));
        }
        if parts.is_empty() {
            return emit_run("", default_bold);
        }
        parts
            .into_iter()
            .map(|(chunk, bold)| emit_run(chunk, bold))
            .collect::<Vec<_>>()
            .join("")
    }

    fn is_indented_sub_item(raw_line: &str) -> bool {
        if raw_line.starts_with("  ") || raw_line.starts_with('\t') {
            return true;
        }
        let t = raw_line.trim_start().trim_start_matches("**");
        let bytes = t.as_bytes();
        if bytes.len() >= 3
            && bytes[0].is_ascii_lowercase()
            && bytes[1] == b'.'
            && matches!(bytes[2], b' ' | b'\t')
        {
            return true;
        }
        if let Some(rest) = t.strip_prefix('(') {
            if let Some(close) = rest.find(')') {
                if (1..=3).contains(&close)
                    && rest[..close].bytes().all(|b| b.is_ascii_alphanumeric())
                    && matches!(rest.as_bytes().get(close + 1), Some(b' ') | Some(b'\t'))
                {
                    return true;
                }
            }
        }
        t.starts_with("- ") || t.starts_with("• ") || t.starts_with("– ")
    }

    fn parse_sect_page_budget_dxa(xml: &str) -> u32 {
        let sect_start = xml.rfind("<w:sectPr").unwrap_or(0);
        let sect = &xml[sect_start..];
        let pg_h = Regex::new(r#"<w:pgSz\b[^>]*w:h="(\d+)""#)
            .ok()
            .and_then(|re| re.captures(sect))
            .and_then(|c| c[1].parse::<u32>().ok())
            .unwrap_or(16838);
        let top_mar = Regex::new(r#"<w:pgMar\b[^>]*w:top="(\d+)""#)
            .ok()
            .and_then(|re| re.captures(sect))
            .and_then(|c| c[1].parse::<u32>().ok())
            .unwrap_or(720);
        let bottom_mar = Regex::new(r#"<w:pgMar\b[^>]*w:bottom="(\d+)""#)
            .ok()
            .and_then(|re| re.captures(sect))
            .and_then(|c| c[1].parse::<u32>().ok())
            .unwrap_or(720);
        pg_h.saturating_sub(top_mar + bottom_mar)
    }

    fn is_internal_document_remark_line(doc: &Document, line: &str) -> bool {
        let is_inv = doc.doc_type.eq_ignore_ascii_case("Invoice");
        let is_rec = doc.doc_type.eq_ignore_ascii_case("Receipt");
        if !is_inv && !is_rec {
            return false;
        }
        let lower = line.trim().to_ascii_lowercase();
        if lower == "auto-recorded on status paid" || lower == "recorded on status paid" {
            return true;
        }
        if is_inv {
            if lower.starts_with("generated from recurring schedule:") {
                return true;
            }
            if doc.recurring_schedule_id.is_some()
                && lower == "recurring maintenance & retainer"
            {
                return true;
            }
        }
        false
    }

    fn xml_placeholder_re() -> &'static Regex {
        static RE: OnceLock<Regex> = OnceLock::new();
        RE.get_or_init(|| Regex::new(r"\{\{[A-Za-z0-9_]+\}\}").unwrap())
    }

    fn xml_block_break_re() -> &'static Regex {
        static RE: OnceLock<Regex> = OnceLock::new();
        RE.get_or_init(|| {
            Regex::new(r"(?:</w:(?:p|tr|tc)\s*>|<w:(?:br|tab|cr)\b[^>]*/?>)").unwrap()
        })
    }

    fn paragraph_has_structural_content(p_xml: &str) -> bool {
        [
            "<w:drawing",
            "<w:sectPr",
            "<w:fldChar",
            "<w:fldSimple",
            "<w:bookmarkStart",
            "<w:sdt",
            "<w:pict",
            "<w:object",
        ]
        .iter()
        .any(|marker| p_xml.contains(marker))
    }

    fn is_standalone_empty_remarks_table(rem_tbl_xml: &str) -> bool {
        if Self::paragraph_has_structural_content(rem_tbl_xml) {
            return false;
        }
        let with_breaks = Self::xml_block_break_re().replace_all(rem_tbl_xml, " ");
        let without_tags = Self::xml_tag_re().replace_all(&with_breaks, "");
        let without_placeholders = Self::xml_placeholder_re().replace_all(&without_tags, " ");
        let unescaped = without_placeholders
            .replace("&amp;", "&")
            .replace("&nbsp;", " ")
            .replace("&#160;", " ");
        let tokens: Vec<String> = unescaped
            .split(|c: char| {
                c.is_whitespace()
                    || matches!(
                        c,
                        ':' | '：'
                            | '/'
                            | '／'
                            | '-'
                            | '–'
                            | '—'
                            | '|'
                            | '｜'
                            | '('
                            | ')'
                            | '（'
                            | '）'
                            | '['
                            | ']'
                    )
            })
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase())
            .collect();
        if tokens.is_empty() {
            return true;
        }
        tokens.len() <= 8
            && tokens.iter().all(|t| {
                matches!(
                    t.as_str(),
                    "remarks"
                        | "remark"
                        | "備註"
                        | "notes"
                        | "note"
                        | "terms"
                        | "conditions"
                        | "and"
                        | "&"
                        | "條款及細則"
                        | "備註及條款"
                        | "條款"
                )
            })
            && tokens.iter().any(|t| {
                matches!(
                    t.as_str(),
                    "remarks"
                        | "remark"
                        | "備註"
                        | "notes"
                        | "note"
                        | "conditions"
                        | "條款及細則"
                        | "備註及條款"
                )
            })
    }

    fn apply_remarks_and_appendix(
        xml: &str,
        doc: &Document,
        appendix_dims: Option<(u32, u32)>,
    ) -> String {
        let tc_terms = doc
            .terms_conditions
            .as_deref()
            .unwrap_or("")
            .replace("\r\n", "\n");
        let tc_lines: Vec<String> = tc_terms
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !Self::is_internal_document_remark_line(doc, s))
            .map(str::to_string)
            .collect();
        let raw_notes = doc.notes.as_deref().unwrap_or("").replace("\r\n", "\n");
        let note_lines: Vec<String> = raw_notes
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !Self::is_internal_document_remark_line(doc, s))
            .map(str::to_string)
            .collect();

        // Deduplicate lines across terms_conditions and notes (notes PAYMENT TERMS wins if both specify it)
        let notes_has_payment_terms = note_lines
            .iter()
            .any(|l| l.to_ascii_lowercase().starts_with("payment terms:"));
        let mut combined_lines: Vec<String> = Vec::new();
        for l in &tc_lines {
            if notes_has_payment_terms && l.to_ascii_lowercase().starts_with("payment terms:") {
                continue;
            }
            if !combined_lines.iter().any(|e| e.eq_ignore_ascii_case(l)) {
                combined_lines.push(l.clone());
            }
        }
        for l in &note_lines {
            if !combined_lines.iter().any(|e| e.eq_ignore_ascii_case(l)) {
                combined_lines.push(l.clone());
            }
        }

        // Prefer placing Remarks text + optional Appendix inside the Remarks `<w:tc>` cell when present
        if let Some(anchor_idx) = xml
            .find("{{Notes}}")
            .or_else(|| xml.find("{{TermsConditions}}"))
        {
            if doc.doc_type.eq_ignore_ascii_case("Invoice")
                && combined_lines.is_empty()
                && appendix_dims.is_none()
            {
                if let Some(rem_tbl_start) = Self::rfind_xml_tag(&xml[..anchor_idx], "w:tbl") {
                    if let Some(rem_tbl_end) =
                        Self::find_matching_xml_close(xml, rem_tbl_start, "w:tbl")
                    {
                        if rem_tbl_end > anchor_idx {
                            let rem_tbl_xml = &xml[rem_tbl_start..rem_tbl_end];
                            if !rem_tbl_xml.contains("{{ItemDescription}}")
                                && !rem_tbl_xml.contains("{{PaymentNotes}}")
                                && !rem_tbl_xml.contains("{{GrandTotal}}")
                                && Self::is_standalone_empty_remarks_table(rem_tbl_xml)
                            {
                                let mut strip_end = rem_tbl_end;
                                let tail = &xml[rem_tbl_end..];
                                let leading_ws = tail.len() - tail.trim_start().len();
                                let trimmed_tail = &tail[leading_ws..];
                                if trimmed_tail.starts_with("<w:p") {
                                    if let Some(p_mat) = Self::xml_para_re().find(trimmed_tail) {
                                        if p_mat.start() == 0 {
                                            let p_str = p_mat.as_str();
                                            let plain = Self::xml_tag_re().replace_all(p_str, "");
                                            if plain.trim().is_empty()
                                                && !p_str.contains("<w:br")
                                                && !Self::paragraph_has_structural_content(p_str)
                                            {
                                                strip_end += leading_ws + p_mat.end();
                                            }
                                        }
                                    }
                                }
                                return format!("{}{}", &xml[..rem_tbl_start], &xml[strip_end..]);
                            }
                        }
                    }
                }
            }
            if let Some(tc_open) = Self::rfind_xml_tag(&xml[..anchor_idx], "w:tc") {
                if !xml[tc_open..anchor_idx].contains("</w:tc>") {
                    if let Some(tc_close_rel) = xml[anchor_idx..].find("</w:tc>") {
                        let tc_close = anchor_idx + tc_close_rel;
                        let content_floor = xml[tc_open..tc_close]
                            .find("</w:tcPr>")
                            .map(|rel| tc_open + rel + "</w:tcPr>".len())
                            .or_else(|| xml[tc_open..tc_close].find('>').map(|rel| tc_open + rel + 1))
                            .unwrap_or(tc_open);

                        let has_app_title = doc
                            .appendix_title
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .is_some();

                        // Estimate post-Remarks paragraphs so Page 2 appendix auto-fits cleanly without Page 3 spillover
                        let remarks_tbl_end = xml[tc_close..]
                            .find("</w:tbl>")
                            .map(|r| tc_close + r + "</w:tbl>".len())
                            .unwrap_or(tc_close);
                        let sect_start = xml.rfind("<w:sectPr").unwrap_or(xml.len());
                        let post_slice = if remarks_tbl_end < sect_start {
                            &xml[remarks_tbl_end..sect_start]
                        } else {
                            ""
                        };
                        let p_re = Regex::new(r"(?s)<w:p\b[^>]*>.*?</w:p>").unwrap();
                        let tag_strip_re = Regex::new(r"<[^>]+>").unwrap();
                        let post_visual_lines: u32 = p_re
                            .find_iter(post_slice)
                            .map(|m| {
                                let plain = tag_strip_re.replace_all(m.as_str(), "");
                                let chars = plain.trim().chars().count();
                                if chars == 0 {
                                    1
                                } else {
                                    ((chars + 94) / 95) as u32
                                }
                            })
                            .sum();
                        let remarks_visual_lines: u32 = combined_lines
                            .iter()
                            .map(|l| ((l.chars().count().max(1) + 94) / 95) as u32)
                            .sum();

                        let mut cell_xml = String::new();
                        let last_text_idx = combined_lines.len().saturating_sub(1);
                        for (i, line) in combined_lines.iter().enumerate() {
                            let before = if i == 0 { "40" } else { "0" };
                            let after = if i == last_text_idx {
                                if appendix_dims.is_some() { "120" } else { "80" }
                            } else {
                                "60"
                            };
                            let runs = if line.contains("**") {
                                Self::render_inline_bold_runs(line, false, "20")
                            } else if let Some(colon_idx) = line.find(':') {
                                let prefix = line[..colon_idx].trim();
                                if prefix.eq_ignore_ascii_case("payment terms")
                                    || prefix.eq_ignore_ascii_case("validity")
                                {
                                    format!(
                                        "{}{}",
                                        Self::render_inline_bold_runs(&line[..=colon_idx], true, "20"),
                                        Self::render_inline_bold_runs(&line[colon_idx + 1..], false, "20")
                                    )
                                } else {
                                    Self::render_inline_bold_runs(line, false, "20")
                                }
                            } else {
                                Self::render_inline_bold_runs(line, false, "20")
                            };
                            cell_xml.push_str(&format!(
                                r#"<w:p><w:pPr><w:spacing w:before="{before}" w:after="{after}"/></w:pPr>{runs}</w:p>"#,
                                before = before,
                                after = after,
                                runs = runs
                            ));
                        }

                        if let Some((w_px, h_px)) = appendix_dims {
                            let usable_dxa = Self::parse_sect_page_budget_dxa(xml);
                            let overhead_dxa = 1_350
                                + remarks_visual_lines * 320
                                + if has_app_title { 340 } else { 0 }
                                + post_visual_lines * 410;
                            let mut max_cy_dxa = usable_dxa.saturating_sub(overhead_dxa).clamp(4_320, 10_800);
                            if post_visual_lines > 0 {
                                max_cy_dxa = max_cy_dxa.min(9_250);
                            }
                            let max_cx: u64 = 5_760_000;
                            let max_cy: u64 = (max_cy_dxa as u64) * 635;
                            let w_u = (w_px.max(1)) as u64;
                            let h_u = (h_px.max(1)) as u64;
                            let mut cx = max_cx;
                            let mut cy = (cx * h_u) / w_u;
                            if cy > max_cy {
                                cy = max_cy;
                                cx = (cy * w_u) / h_u;
                            }
                            let inline_drawing = format!(
                                r#"<wp:inline distT="0" distB="0" distL="0" distR="0" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"><wp:extent cx="{cx}" cy="{cy}"/><wp:docPr id="9001" name="AppendixImage"/><a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="9001" name="AppendixImage"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="rIdAppendixImg" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline>"#
                            );
                            if let Some(t) = doc.appendix_title.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                                let top_before = if combined_lines.is_empty() { "40" } else { "80" };
                                cell_xml.push_str(&format!(
                                    r#"<w:p><w:pPr><w:spacing w:before="{top_before}" w:after="60"/></w:pPr><w:r><w:rPr><w:b/><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr><w:t xml:space="preserve">{title}</w:t></w:r></w:p>"#,
                                    top_before = top_before,
                                    title = Self::xml_escape(t)
                                ));
                            }
                            let img_before = if combined_lines.is_empty() && !has_app_title { "40" } else { "80" };
                            cell_xml.push_str(&format!(
                                r#"<w:p><w:pPr><w:spacing w:before="{img_before}" w:after="60"/></w:pPr><w:r><w:drawing>{drawing}</w:drawing></w:r></w:p>"#,
                                img_before = img_before,
                                drawing = inline_drawing
                            ));
                        }

                        if cell_xml.is_empty() {
                            cell_xml.push_str(r#"<w:p><w:pPr><w:rPr><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr></w:pPr></w:p>"#);
                        }

                        let mut out = String::with_capacity(xml.len() + cell_xml.len());
                        out.push_str(&xml[..content_floor]);
                        out.push_str(&cell_xml);
                        out.push_str(&xml[tc_close..]);
                        return out;
                    }
                }
            }
        }

        if let Some((w_px, h_px)) = appendix_dims {
            return Self::inject_standalone_appendix_table(xml, doc.appendix_title.as_deref(), w_px, h_px);
        }
        xml.to_string()
    }

    fn inject_standalone_appendix_table(
        xml: &str,
        title: Option<&str>,
        width_px: u32,
        height_px: u32,
    ) -> String {
        let w_px = (width_px.max(1)) as u64;
        let h_px = (height_px.max(1)) as u64;
        let max_cx: u64 = 5_760_000;
        let max_cy: u64 = 6_858_000;
        let mut cx = max_cx;
        let mut cy = (cx * h_px) / w_px;
        if cy > max_cy {
            cy = max_cy;
            cx = (cy * w_px) / h_px;
        }
        let inline_drawing = format!(
            r#"<wp:inline distT="0" distB="0" distL="0" distR="0" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"><wp:extent cx="{cx}" cy="{cy}"/><wp:docPr id="9001" name="AppendixImage"/><a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="9001" name="AppendixImage"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="rIdAppendixImg" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline>"#
        );
        let title_row = title
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(|t| {
                format!(
                    r#"<w:tr><w:tc><w:tcPr><w:shd w:val="clear" w:color="auto" w:fill="E2E8F0"/><w:tcMar><w:top w:w="80" w:type="dxa"/><w:left w:w="120" w:type="dxa"/><w:bottom w:w="80" w:type="dxa"/><w:right w:w="120" w:type="dxa"/></w:tcMar></w:tcPr><w:p><w:r><w:rPr><w:b/><w:sz w:val="20"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r></w:p></w:tc></w:tr>"#,
                    Self::xml_escape(t)
                )
            })
            .unwrap_or_default();

        let drawing_xml = format!(
            r#"<w:p><w:pPr><w:spacing w:before="120" w:after="120"/></w:pPr></w:p><w:tbl><w:tblPr><w:tblW w:w="9000" w:type="dxa"/><w:tblBorders><w:top w:val="single" w:sz="6" w:space="0" w:color="CBD5E1"/><w:left w:val="single" w:sz="6" w:space="0" w:color="CBD5E1"/><w:bottom w:val="single" w:sz="6" w:space="0" w:color="CBD5E1"/><w:right w:val="single" w:sz="6" w:space="0" w:color="CBD5E1"/></w:tblBorders></w:tblPr>{title_row}<w:tr><w:tc><w:tcPr><w:tcMar><w:top w:w="100" w:type="dxa"/><w:left w:w="100" w:type="dxa"/><w:bottom w:w="100" w:type="dxa"/><w:right w:w="100" w:type="dxa"/></w:tcMar></w:tcPr><w:p><w:r><w:drawing>{inline_drawing}</w:drawing></w:r></w:p></w:tc></w:tr></w:tbl><w:p><w:pPr><w:spacing w:before="80" w:after="120"/></w:pPr></w:p>"#
        );

        let insert_idx = xml
            .find(">Payment<")
            .and_then(|p_idx| Self::rfind_xml_tag(&xml[..p_idx], "w:tbl"))
            .or_else(|| xml.rfind("<w:sectPr"))
            .or_else(|| xml.rfind("</w:body>"));

        if let Some(idx) = insert_idx {
            let mut out = String::with_capacity(xml.len() + drawing_xml.len());
            out.push_str(&xml[..idx]);
            out.push_str(&drawing_xml);
            out.push_str(&xml[idx..]);
            out
        } else {
            xml.to_string()
        }
    }

    fn format_money(amount: rust_decimal::Decimal, mode: &str) -> String {
        let rounded = amount.round_dp(2);
        let s = format!("{:.2}", rounded);
        let (neg, unsigned) = if let Some(rest) = s.strip_prefix('-') {
            ("-", rest)
        } else {
            ("", s.as_str())
        };
        let (int_part, dec_part) = unsigned.split_once('.').unwrap_or((unsigned, "00"));
        let mut with_commas = String::with_capacity(int_part.len() + int_part.len() / 3);
        for (i, ch) in int_part.chars().rev().enumerate() {
            if i > 0 && i % 3 == 0 {
                with_commas.push(',');
            }
            with_commas.push(ch);
        }
        let int_fmt: String = with_commas.chars().rev().collect();
        if mode == "trim_zero" && dec_part == "00" {
            format!("{}{}", neg, int_fmt)
        } else {
            format!("{}{}.{}", neg, int_fmt, dec_part)
        }
    }

    fn format_date_str(iso_date: &str, fmt: &str) -> String {
        let trimmed = iso_date.trim();
        let Ok(d) = chrono::NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") else {
            return trimmed.to_string();
        };
        match fmt {
            "DD-MM-YYYY" => d.format("%d-%m-%Y").to_string(),
            "DD/MM/YYYY" => d.format("%d/%m/%Y").to_string(),
            "MM/DD/YYYY" => d.format("%m/%d/%Y").to_string(),
            "DD MMM YYYY" => d.format("%d %b %Y").to_string(),
            _ => d.format("%Y-%m-%d").to_string(),
        }
    }

    fn rfind_xml_tag(haystack: &str, tag_name: &str) -> Option<usize> {
        let needle = format!("<{}", tag_name);
        let mut search_end = haystack.len();
        while let Some(pos) = haystack[..search_end].rfind(&needle) {
            let after = haystack.as_bytes().get(pos + needle.len()).copied();
            if matches!(
                after,
                Some(b'>') | Some(b' ') | Some(b'\t') | Some(b'\r') | Some(b'\n') | Some(b'/')
            ) {
                return Some(pos);
            }
            search_end = pos;
        }
        None
    }

    fn format_dollar_summary_money(
        amount: rust_decimal::Decimal,
        amount_decimal_mode: &str,
        neg: bool,
    ) -> String {
        let abs_val = amount.abs();
        let mode = if abs_val.fract().is_zero() {
            "trim_zero"
        } else {
            amount_decimal_mode
        };
        let formatted = Self::format_money(abs_val, mode);
        if neg {
            format!("-${}", formatted)
        } else {
            format!("${}", formatted)
        }
    }

    fn apply_manday_table_structure(
        xml: &str,
        doc: &Document,
        currency_label: &str,
        amount_decimal_mode: &str,
    ) -> String {
        let tbl_re = Regex::new(r"(?s)<w:tbl\b[^>]*>.*?</w:tbl>").unwrap();
        let tr_re = Regex::new(r"(?s)<w:tr\b[^>]*>.*?</w:tr>").unwrap();
        let tc_re = Regex::new(r"(?s)<w:tc\b[^>]*>.*?</w:tc>").unwrap();
        let tag_re = Regex::new(r"<[^>]+>").unwrap();

        let mut target_span: Option<(usize, usize)> = None;
        for m in tbl_re.find_iter(xml) {
            let tbl_str = m.as_str();
            if let Some(first_tr) = tr_re.find(tbl_str) {
                let plain_first_tr = tag_re.replace_all(first_tr.as_str(), "");
                if (plain_first_tr.contains("Description") || plain_first_tr.contains("說明"))
                    && (plain_first_tr.contains("Item")
                        || tbl_str.contains("{{GrandTotal}}")
                        || tbl_str.contains("{{TotalAmount}}")
                        || tbl_str.contains("Man-Day")
                        || plain_first_tr.contains("Amount"))
                {
                    target_span = Some((m.start(), m.end()));
                    break;
                }
            }
        }
        let Some((tbl_start, tbl_end)) = target_span else {
            return xml.to_string();
        };
        let tbl_xml = &xml[tbl_start..tbl_end];

        let rows: Vec<&str> = tr_re.find_iter(tbl_xml).map(|m| m.as_str()).collect();
        if rows.len() < 2 {
            return xml.to_string();
        }
        let first_tr_start = tr_re.find(tbl_xml).map(|m| m.start()).unwrap_or(0);

        let header_cells: Vec<_> = tc_re.find_iter(rows[0]).collect();
        let header_row = if let Some(last_tc) = header_cells.last() {
            let tc_str = last_tc.as_str();
            let floor = tc_str
                .find("</w:tcPr>")
                .map(|p| p + "</w:tcPr>".len())
                .or_else(|| tc_str.find('>').map(|p| p + 1))
                .unwrap_or(0);
            let close_rel = tc_str.rfind("</w:tc>").unwrap_or(tc_str.len());
            let mut new_last_tc = String::with_capacity(tc_str.len());
            new_last_tc.push_str(&tc_str[..floor]);
            new_last_tc.push_str(
                r#"<w:p><w:pPr><w:rPr><w:b/><w:sz w:val="22"/></w:rPr></w:pPr><w:r><w:rPr><w:b/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr><w:t>Man-Day</w:t></w:r></w:p>"#,
            );
            new_last_tc.push_str(&tc_str[close_rel..]);
            format!(
                "{}{}{}",
                &rows[0][..last_tc.start()],
                new_last_tc,
                &rows[0][last_tc.end()..]
            )
        } else {
            rows[0].to_string()
        };

        let item_count = doc.items.len().max(1);
        let mut rebuilt = String::with_capacity(tbl_xml.len() + 1024);
        rebuilt.push_str(&tbl_xml[..first_tr_start]);
        rebuilt.push_str(&header_row);
        for row in rows.iter().skip(1).take(item_count) {
            rebuilt.push_str(row);
        }

        let make_summary_row = |label: &str, value: &str, bold_label: bool, bold_val: bool| -> String {
            let lbl_b = if bold_label { "<w:b/>" } else { "<w:b w:val=\"0\"/>" };
            let val_b = if bold_val { "<w:b/>" } else { "<w:b w:val=\"0\"/>" };
            let val_sz = if bold_val { "22" } else { "20" };
            format!(
                r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="8784" w:type="dxa"/><w:gridSpan w:val="2"/></w:tcPr><w:p><w:pPr><w:jc w:val="right"/><w:rPr>{lbl_b}<w:sz w:val="22"/></w:rPr></w:pPr><w:r><w:rPr>{lbl_b}<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr><w:t xml:space="preserve">{label}</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="1672" w:type="dxa"/></w:tcPr><w:p><w:pPr><w:rPr>{val_b}<w:sz w:val="{val_sz}"/></w:rPr></w:pPr><w:r><w:rPr>{val_b}<w:sz w:val="{val_sz}"/><w:szCs w:val="{val_sz}"/></w:rPr><w:t xml:space="preserve">{value}</w:t></w:r></w:p></w:tc></w:tr>"#,
                lbl_b = lbl_b,
                val_b = val_b,
                val_sz = val_sz,
                label = Self::xml_escape(label),
                value = Self::xml_escape(value),
            )
        };

        let total_days: rust_decimal::Decimal = doc.items.iter().map(|i| i.quantity).sum();
        rebuilt.push_str(&make_summary_row(
            "Total",
            &Self::format_trimmed_decimal(total_days),
            true,
            true,
        ));

        let cur = if currency_label.trim().is_empty() {
            "HKD"
        } else {
            currency_label.trim()
        };
        if doc.discount_amount > rust_decimal::Decimal::ZERO {
            let disc_label = doc
                .discount_label
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| {
                    let hundred = rust_decimal::Decimal::from(100);
                    if doc.subtotal > rust_decimal::Decimal::ZERO
                        && (doc.discount_amount * hundred) % doc.subtotal
                            == rust_decimal::Decimal::ZERO
                    {
                        format!(
                            "Special Discount ({}% off)",
                            ((doc.discount_amount * hundred) / doc.subtotal).trunc()
                        )
                    } else {
                        "Discount".to_string()
                    }
                });
            rebuilt.push_str(&make_summary_row(
                &format!("Total Amount ({})", cur),
                &Self::format_dollar_summary_money(doc.subtotal, amount_decimal_mode, false),
                false,
                false,
            ));
            rebuilt.push_str(&make_summary_row(
                &disc_label,
                &Self::format_dollar_summary_money(doc.discount_amount, amount_decimal_mode, true),
                false,
                false,
            ));
            rebuilt.push_str(&make_summary_row(
                &format!("Total Amount After Discount ({})", cur),
                &Self::format_dollar_summary_money(doc.total_amount, amount_decimal_mode, false),
                true,
                true,
            ));
        } else {
            rebuilt.push_str(&make_summary_row(
                &format!("Total Amount ({})", cur),
                &Self::format_dollar_summary_money(doc.total_amount, amount_decimal_mode, false),
                true,
                true,
            ));
        }
        rebuilt.push_str("</w:tbl>");

        let mut out = String::with_capacity(xml.len() + rebuilt.len());
        out.push_str(&xml[..tbl_start]);
        out.push_str(&rebuilt);
        out.push_str(&xml[tbl_end..]);
        out
    }

    fn replace_description_with_bold(row_xml: &str, desc: &str) -> String {
        let normalized = desc.replace("\r\n", "\n");
        let Some(tag_idx) = row_xml.find("{{ItemDescription}}") else {
            return row_xml.to_string();
        };
        if let (Some(p_start), Some(p_end_rel)) = (
            Self::rfind_xml_tag(&row_xml[..tag_idx], "w:p"),
            row_xml[tag_idx..].find("</w:p>"),
        ) {
            let p_end = tag_idx + p_end_rel + "</w:p>".len();
            let mut paras = String::new();
            let lines: Vec<&str> = if normalized.is_empty() {
                vec![""]
            } else {
                normalized.split('\n').collect()
            };
            for raw_line in lines {
                let indented = Self::is_indented_sub_item(raw_line);
                let line_text = raw_line.trim_start();
                let ind_xml = if indented { r#"<w:ind w:left="432"/>"# } else { "" };
                if line_text.is_empty() {
                    paras.push_str(
                        r#"<w:p><w:pPr><w:spacing w:before="20" w:after="40"/></w:pPr></w:p>"#,
                    );
                } else {
                    let runs = Self::render_inline_bold_runs(line_text, false, "20");
                    paras.push_str(&format!(
                        r#"<w:p><w:pPr><w:spacing w:before="20" w:after="40"/>{ind_xml}</w:pPr>{runs}</w:p>"#,
                        ind_xml = ind_xml,
                        runs = runs,
                    ));
                }
            }
            let mut out = String::with_capacity(row_xml.len() + paras.len());
            out.push_str(&row_xml[..p_start]);
            out.push_str(&paras);
            out.push_str(&row_xml[p_end..]);
            return out;
        }
        row_xml.replace("{{ItemDescription}}", &Self::xml_escape(&normalized))
    }

    fn render_contact_cell_paragraphs(lines: &[String]) -> String {
        if lines.is_empty() {
            return r#"<w:p><w:pPr><w:rPr><w:sz w:val="20"/></w:rPr></w:pPr></w:p>"#.to_string();
        }
        let mut out = String::new();
        for (idx, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let lower = trimmed.to_ascii_lowercase();
            let runs = if idx == 0 {
                Self::render_inline_bold_runs(trimmed, !trimmed.contains("**"), "20")
            } else if let Some((lbl_part, val_part)) = lower
                .strip_prefix("email:")
                .map(|r| ("Email: ", &trimmed[trimmed.len() - r.len()..]))
                .or_else(|| {
                    trimmed
                        .strip_prefix("電郵:")
                        .map(|r| ("電郵: ", r))
                        .or_else(|| trimmed.strip_prefix("電郵：").map(|r| ("電郵：", r)))
                })
            {
                let email_val = val_part.trim();
                format!(
                    r#"<w:r><w:rPr><w:b w:val="0"/><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r><w:r><w:rPr><w:b w:val="0"/><w:color w:val="0563C1"/><w:u w:val="single"/><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r>"#,
                    Self::xml_escape(lbl_part),
                    Self::xml_escape(email_val)
                )
            } else {
                Self::render_inline_bold_runs(trimmed, false, "20")
            };
            out.push_str(&format!(
                r#"<w:p><w:pPr><w:rPr><w:sz w:val="20"/></w:rPr></w:pPr>{}</w:p>"#,
                runs
            ));
        }
        if out.is_empty() {
            out.push_str(r#"<w:p><w:pPr><w:rPr><w:sz w:val="20"/></w:rPr></w:pPr></w:p>"#);
        }
        out
    }

    fn apply_quotation_prepared_blocks(
        xml: &str,
        company: &CompanyProfile,
        client: &Client,
        doc: &Document,
    ) -> String {
        let marker = "{{ClientName}} ({{ContactPerson}})";
        let Some(marker_idx) = xml.find(marker) else {
            return xml.to_string();
        };
        let Some(tr_start) = Self::rfind_xml_tag(&xml[..marker_idx], "w:tr") else {
            return xml.to_string();
        };
        let Some(tr_end_rel) = xml[tr_start..].find("</w:tr>") else {
            return xml.to_string();
        };
        let tr_end = tr_start + tr_end_rel + "</w:tr>".len();
        let row_xml = &xml[tr_start..tr_end];

        let mut for_lines: Vec<String> = Vec::new();
        if let Some(custom_for) = doc.prepared_for.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            for line in custom_for.replace("\r\n", "\n").lines() {
                let t = line.trim();
                if !t.is_empty() {
                    for_lines.push(t.to_string());
                }
            }
        } else {
            if let Some(ref cp) = client.contact_person {
                let t = cp.trim();
                if !t.is_empty() {
                    for_lines.push(t.to_string());
                }
            }
            if !client.company_name.trim().is_empty() {
                for_lines.push(client.company_name.trim().to_string());
            }
            if let Some(ref addr) = client.billing_address {
                for line in addr.replace("\r\n", "\n").lines() {
                    let t = line.trim();
                    if !t.is_empty() {
                        for_lines.push(t.to_string());
                    }
                }
            }
            if let Some(ref ph) = client.phone {
                let t = ph.trim();
                if !t.is_empty() {
                    for_lines.push(format!("Phone: {}", t));
                }
            }
            if let Some(ref em) = client.email {
                let t = em.trim();
                if !t.is_empty() {
                    for_lines.push(format!("Email: {}", t));
                }
            }
        }

        let mut by_lines: Vec<String> = Vec::new();
        if let Some(custom_by) = doc.prepared_by.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            for line in custom_by.replace("\r\n", "\n").lines() {
                let t = line.trim();
                if !t.is_empty() {
                    by_lines.push(t.to_string());
                }
            }
        } else if !company.prepared_by_name.trim().is_empty() {
            by_lines.push(company.prepared_by_name.trim().to_string());
            if !company.prepared_by_title.trim().is_empty() {
                by_lines.push(company.prepared_by_title.trim().to_string());
            }
            if !company.prepared_by_phone.trim().is_empty() {
                by_lines.push(format!("Mobile: {}", company.prepared_by_phone.trim()));
            }
            if !company.prepared_by_email.trim().is_empty() {
                by_lines.push(format!("Email: {}", company.prepared_by_email.trim()));
            }
        } else {
            if !company.company_name_en.trim().is_empty() {
                by_lines.push(company.company_name_en.trim().to_string());
            }
            if !company.br_number.trim().is_empty() {
                by_lines.push(format!("BR: {}", company.br_number.trim()));
            }
            if !company.phone.trim().is_empty() {
                by_lines.push(format!("Tel: {}", company.phone.trim()));
            }
            if !company.email.trim().is_empty() {
                by_lines.push(format!("Email: {}", company.email.trim()));
            }
        }

        let tc_re = Regex::new(r"(?s)<w:tc\b[^>]*>.*?</w:tc>").unwrap();
        let mut cell_idx = 0usize;
        let rebuilt_row = tc_re
            .replace_all(row_xml, |caps: &regex::Captures| {
                let cell = &caps[0];
                let idx = cell_idx;
                cell_idx += 1;
                let lines = if idx == 0 {
                    &for_lines
                } else if idx == 1 {
                    &by_lines
                } else {
                    return cell.to_string();
                };
                let floor = cell
                    .find("</w:tcPr>")
                    .map(|p| p + "</w:tcPr>".len())
                    .or_else(|| cell.find('>').map(|p| p + 1))
                    .unwrap_or(0);
                let Some(close_rel) = cell.rfind("</w:tc>") else {
                    return cell.to_string();
                };
                format!(
                    "{}{}{}",
                    &cell[..floor],
                    Self::render_contact_cell_paragraphs(lines),
                    &cell[close_rel..]
                )
            })
            .to_string();

        let mut out = String::with_capacity(xml.len() + rebuilt_row.len());
        out.push_str(&xml[..tr_start]);
        out.push_str(&rebuilt_row);
        out.push_str(&xml[tr_end..]);
        out
    }

    fn apply_bill_to_contact_block(xml: &str, client: &Client) -> String {
        let marker = "{{ClientName}} - {{BillingAddress}}";
        if !xml.contains(marker) {
            return xml.to_string();
        }
        let mut lines: Vec<(String, bool, bool)> = Vec::new();
        if let Some(ref cp) = client.contact_person {
            let t = cp.trim();
            if !t.is_empty() {
                lines.push((t.to_string(), true, false));
            }
        }
        if let Some(ref addr) = client.billing_address {
            let t = addr.trim();
            if !t.is_empty() {
                lines.push((t.to_string(), false, false));
            }
        }
        if !client.company_name.trim().is_empty() {
            lines.push((client.company_name.trim().to_string(), lines.is_empty(), false));
        }
        if let Some(ref ph) = client.phone {
            let t = ph.trim();
            if !t.is_empty() {
                lines.push((format!("Phone: {}", t), false, false));
            }
        }
        if let Some(ref em) = client.email {
            let t = em.trim();
            if !t.is_empty() {
                lines.push((t.to_string(), false, true));
            }
        }
        let mut replacement = String::new();
        for (i, (line, bold, is_email)) in lines.iter().enumerate() {
            if i > 0 {
                replacement.push_str(
                    r#"</w:t></w:r><w:r><w:rPr><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr><w:br/></w:r>"#,
                );
            } else {
                replacement.push_str("</w:t></w:r>");
            }
            if *is_email {
                replacement.push_str(&format!(
                    r#"<w:r><w:rPr><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr><w:t xml:space="preserve">Email: </w:t></w:r><w:r><w:rPr><w:color w:val="0563C1"/><w:u w:val="single"/><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr><w:t xml:space="preserve">{}"#,
                    Self::xml_escape(line)
                ));
            } else if *bold {
                replacement.push_str(&format!(
                    r#"<w:r><w:rPr><w:b/><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr><w:t xml:space="preserve">{}"#,
                    Self::xml_escape(line)
                ));
            } else {
                replacement.push_str(&format!(
                    r#"<w:r><w:rPr><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr><w:t xml:space="preserve">{}"#,
                    Self::xml_escape(line)
                ));
            }
        }
        xml.replace(marker, &replacement)
    }

    fn reorder_due_date_after_issue_date(xml: &str) -> String {
        let Some(issue_idx) = xml.find("{{IssueDate}}") else {
            return xml.to_string();
        };
        let Some(due_idx) = xml.find("{{DueDate}}") else {
            return xml.to_string();
        };
        if due_idx < issue_idx {
            return xml.to_string();
        }
        let Some(tbl_start) = xml[..issue_idx].rfind("<w:tbl") else {
            return xml.to_string();
        };
        let Some(tbl_end_rel) = xml[tbl_start..].find("</w:tbl>") else {
            return xml.to_string();
        };
        let tbl_end = tbl_start + tbl_end_rel + "</w:tbl>".len();
        if due_idx > tbl_end {
            return xml.to_string();
        }
        let tbl_xml = &xml[tbl_start..tbl_end];
        let tr_re = Regex::new(r"(?s)<w:tr\b[^>]*>.*?</w:tr>").unwrap();
        let rows: Vec<String> = tr_re
            .find_iter(tbl_xml)
            .map(|m| m.as_str().to_string())
            .collect();
        let issue_pos = rows.iter().position(|r| r.contains("{{IssueDate}}"));
        let due_pos = rows.iter().position(|r| r.contains("{{DueDate}}"));
        let (Some(ip), Some(dp)) = (issue_pos, due_pos) else {
            return xml.to_string();
        };
        if dp == ip + 1 {
            return xml.to_string();
        }
        let mut reordered = rows.clone();
        let due_row = reordered.remove(dp);
        let insert_at = if dp < ip { ip } else { ip + 1 };
        reordered.insert(insert_at, due_row);

        let first_tr_start = tr_re.find(tbl_xml).map(|m| m.start()).unwrap_or(0);
        let last_tr_end = tr_re.find_iter(tbl_xml).last().map(|m| m.end()).unwrap_or(tbl_xml.len());
        let mut new_tbl = String::with_capacity(tbl_xml.len());
        new_tbl.push_str(&tbl_xml[..first_tr_start]);
        for r in reordered {
            new_tbl.push_str(&r);
        }
        new_tbl.push_str(&tbl_xml[last_tr_end..]);

        let mut out = String::with_capacity(xml.len());
        out.push_str(&xml[..tbl_start]);
        out.push_str(&new_tbl);
        out.push_str(&xml[tbl_end..]);
        out
    }

    fn xml_tag_re() -> &'static Regex {
        static RE: OnceLock<Regex> = OnceLock::new();
        RE.get_or_init(|| Regex::new(r"<[^>]+>").unwrap())
    }

    fn xml_para_re() -> &'static Regex {
        static RE: OnceLock<Regex> = OnceLock::new();
        RE.get_or_init(|| Regex::new(r"(?s)<w:p\b[^>]*>.*?</w:p>").unwrap())
    }

    fn xml_page_br_re() -> &'static Regex {
        static RE: OnceLock<Regex> = OnceLock::new();
        RE.get_or_init(|| Regex::new(r#"<w:br\b[^>]*w:type="page"[^>]*/?>"#).unwrap())
    }

    fn xml_page_break_before_re() -> &'static Regex {
        static RE: OnceLock<Regex> = OnceLock::new();
        RE.get_or_init(|| Regex::new(r#"<w:pageBreakBefore\b[^>]*/?>"#).unwrap())
    }

    fn xml_tag_matches(raw_tag: &str, prefix: &str) -> bool {
        raw_tag.starts_with(prefix)
            && raw_tag
                .as_bytes()
                .get(prefix.len())
                .map(|b| *b == b'>' || *b == b'/' || b.is_ascii_whitespace())
                .unwrap_or(false)
    }

    fn find_matching_xml_close(xml: &str, open_idx: usize, tag: &str) -> Option<usize> {
        let open_prefix = format!("<{}", tag);
        let close_prefix = format!("</{}", tag);
        let mut depth: usize = 0;
        let mut pos = open_idx;
        while let Some(rel) = xml[pos..].find('<') {
            let lt = pos + rel;
            let gt_rel = xml[lt..].find('>')?;
            let tag_end = lt + gt_rel + 1;
            let raw_tag = &xml[lt..tag_end];
            if Self::xml_tag_matches(raw_tag, &close_prefix) {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(tag_end);
                }
            } else if Self::xml_tag_matches(raw_tag, &open_prefix) && !raw_tag.ends_with("/>") {
                depth += 1;
            }
            pos = tag_end;
        }
        None
    }

    fn top_level_table_rows(tbl_xml: &str) -> Vec<(usize, usize)> {
        let mut rows = Vec::new();
        let mut pos = tbl_xml.find('>').map(|p| p + 1).unwrap_or(0);
        let mut nested_tbl_depth: usize = 0;
        let mut active_tr_start: Option<usize> = None;

        while let Some(rel) = tbl_xml[pos..].find('<') {
            let lt = pos + rel;
            let Some(gt_rel) = tbl_xml[lt..].find('>') else {
                break;
            };
            let tag_end = lt + gt_rel + 1;
            let raw_tag = &tbl_xml[lt..tag_end];

            if Self::xml_tag_matches(raw_tag, "<w:tbl") {
                if !raw_tag.ends_with("/>") {
                    nested_tbl_depth += 1;
                }
            } else if Self::xml_tag_matches(raw_tag, "</w:tbl") {
                nested_tbl_depth = nested_tbl_depth.saturating_sub(1);
            } else if nested_tbl_depth == 0 {
                if Self::xml_tag_matches(raw_tag, "<w:tr") {
                    if raw_tag.ends_with("/>") {
                        rows.push((lt, tag_end));
                    } else if active_tr_start.is_none() {
                        active_tr_start = Some(lt);
                    }
                } else if Self::xml_tag_matches(raw_tag, "</w:tr") {
                    if let Some(start) = active_tr_start.take() {
                        rows.push((start, tag_end));
                    }
                }
            }
            pos = tag_end;
        }
        rows
    }

    fn clean_quotation_item_table_rows(xml: &str, doc: &Document) -> String {
        let Some(desc_idx) = xml.find("{{ItemDescription}}") else {
            return xml.to_string();
        };
        let Some(tbl_start) = Self::rfind_xml_tag(&xml[..desc_idx], "w:tbl") else {
            return xml.to_string();
        };
        let Some(tbl_end) = Self::find_matching_xml_close(xml, tbl_start, "w:tbl") else {
            return xml.to_string();
        };
        let tbl_xml = &xml[tbl_start..tbl_end];

        let tag_re = Self::xml_tag_re();
        let rows = Self::top_level_table_rows(tbl_xml);
        if rows.is_empty() {
            return xml.to_string();
        }
        let first_tr_start = rows[0].0;
        let last_tr_end = rows[rows.len() - 1].1;
        let zero_discount = doc.discount_amount <= rust_decimal::Decimal::ZERO;
        let is_grand_total_row =
            |s: &str| s.contains("{{GrandTotal}}") || s.contains("{{TotalAmount}}");

        let mut remaining_grand_total_rows: usize = rows
            .iter()
            .enumerate()
            .filter(|(idx, (s, e))| {
                let row_str = &tbl_xml[*s..*e];
                *idx > 0
                    && !row_str.contains("{{ItemDescription}}")
                    && !row_str.contains("{{ItemIndex}}")
                    && is_grand_total_row(row_str)
            })
            .count();

        let mut kept = String::with_capacity(tbl_xml.len());
        for (idx, (start, end)) in rows.iter().enumerate() {
            let row_str = &tbl_xml[*start..*end];
            if idx == 0
                || row_str.contains("{{ItemDescription}}")
                || row_str.contains("{{ItemIndex}}")
            {
                kept.push_str(row_str);
                continue;
            }
            let plain = tag_re.replace_all(row_str, "");
            let trimmed = plain.trim();
            if trimmed.is_empty() && !Self::paragraph_has_structural_content(row_str) {
                continue;
            }
            let has_gt = is_grand_total_row(row_str);
            if trimmed.contains("Additional Items") || trimmed.contains("附加選購項目") {
                if !has_gt || remaining_grand_total_rows > 1 {
                    if has_gt {
                        remaining_grand_total_rows -= 1;
                    }
                    continue;
                }
            }
            if trimmed.contains("Sub Total w/ Discount")
                || trimmed.contains("Sub Total with Discount")
                || trimmed.contains("折後總計")
                || trimmed.contains("Net Total")
            {
                let can_drop = if has_gt {
                    remaining_grand_total_rows > 1
                } else {
                    remaining_grand_total_rows >= 1
                };
                if can_drop {
                    if has_gt {
                        remaining_grand_total_rows -= 1;
                    }
                    continue;
                }
            }
            if zero_discount
                && !has_gt
                && (row_str.contains("{{Subtotal}}") || row_str.contains("{{Discount}}"))
            {
                continue;
            }
            kept.push_str(row_str);
        }

        let mut out = String::with_capacity(xml.len());
        out.push_str(&xml[..tbl_start]);
        out.push_str(&tbl_xml[..first_tr_start]);
        out.push_str(&kept);
        out.push_str(&tbl_xml[last_tr_end..]);
        out.push_str(&xml[tbl_end..]);
        out
    }

    fn sync_remarks_page_break(xml: &str, has_appendix_image: bool) -> String {
        let Some(desc_idx) = xml.find("{{ItemDescription}}") else {
            return xml.to_string();
        };
        let Some(items_tbl_start) = Self::rfind_xml_tag(&xml[..desc_idx], "w:tbl") else {
            return xml.to_string();
        };
        let Some(items_tbl_end) = Self::find_matching_xml_close(xml, items_tbl_start, "w:tbl")
        else {
            return xml.to_string();
        };

        let Some(rem_rel) = xml[items_tbl_end..]
            .find("{{TermsConditions}}")
            .or_else(|| xml[items_tbl_end..].find("{{Notes}}"))
        else {
            return xml.to_string();
        };
        let rem_anchor = items_tbl_end + rem_rel;
        let Some(remarks_tbl_start) = Self::rfind_xml_tag(&xml[..rem_anchor], "w:tbl") else {
            return xml.to_string();
        };
        if remarks_tbl_start < items_tbl_end || xml[remarks_tbl_start..rem_anchor].contains("</w:tbl>") {
            return xml.to_string();
        }
        let slice_start = if xml[items_tbl_end..remarks_tbl_start].contains("<w:tbl") {
            xml[..remarks_tbl_start]
                .rfind("</w:tbl>")
                .map(|p| p + "</w:tbl>".len())
                .unwrap_or(items_tbl_end)
        } else {
            items_tbl_end
        };

        let between = &xml[slice_start..remarks_tbl_start];
        let p_re = Self::xml_para_re();
        let page_br_re = Self::xml_page_br_re();
        let page_bb_re = Self::xml_page_break_before_re();
        let tag_re = Self::xml_tag_re();

        let new_between = if !has_appendix_image {
            let mut rebuilt = p_re
                .replace_all(between, |caps: &regex::Captures| {
                    let p_str = &caps[0];
                    let without_br = page_br_re.replace_all(p_str, "");
                    let cleaned = page_bb_re.replace_all(&without_br, "").to_string();
                    let plain = tag_re.replace_all(&cleaned, "");
                    if !plain.trim().is_empty()
                        || Self::paragraph_has_structural_content(&cleaned)
                    {
                        cleaned
                    } else {
                        String::new()
                    }
                })
                .to_string();
            if !p_re.is_match(&rebuilt) {
                rebuilt.push_str(
                    r#"<w:p><w:pPr><w:rPr><w:sz w:val="20"/></w:rPr></w:pPr></w:p>"#,
                );
            }
            rebuilt
        } else if page_br_re.is_match(between) || page_bb_re.is_match(between) {
            between.to_string()
        } else {
            format!(
                r#"{}<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#,
                between
            )
        };

        let mut out = String::with_capacity(xml.len() + new_between.len());
        out.push_str(&xml[..slice_start]);
        out.push_str(&new_between);
        out.push_str(&xml[remarks_tbl_start..]);
        out
    }

    fn strip_qty_and_price_columns(xml: &str) -> String {
        // Locate the line-items table containing {{ItemDescription}}
        let Some(desc_idx) = xml.find("{{ItemDescription}}") else {
            return xml.to_string();
        };
        let Some(tbl_start) = Self::rfind_xml_tag(&xml[..desc_idx], "w:tbl") else {
            return xml.to_string();
        };
        let Some(tbl_end) = Self::find_matching_xml_close(xml, tbl_start, "w:tbl") else {
            return xml.to_string();
        };
        let tbl_xml = &xml[tbl_start..tbl_end];

        let tr_re = Regex::new(r"(?s)<w:tr\b[^>]*>.*?</w:tr>").unwrap();
        let tc_re = Regex::new(r"(?s)<w:tc\b[^>]*>.*?</w:tc>").unwrap();
        let tag_re = Regex::new(r"<[^>]+>").unwrap();

        let mut drop_indices: Vec<usize> = Vec::new();
        if let Some(first_tr) = tr_re.find(tbl_xml) {
            for (idx, tc) in tc_re.find_iter(first_tr.as_str()).enumerate() {
                let plain = tag_re.replace_all(tc.as_str(), "");
                if plain.contains("Quantity") || plain.contains("Unit Price") {
                    drop_indices.push(idx);
                }
            }
        }
        if drop_indices.is_empty() {
            return xml.to_string();
        }

        // Compute extra width to transfer to the Description column (index 1)
        let grid_col_re = Regex::new(r#"<w:gridCol\b[^>]*w:w="(\d+)"[^>]*/>"#).unwrap();
        let mut extra_w: u64 = 0;
        let mut new_tbl_xml = tbl_xml.to_string();
        if let Some(gs) = tbl_xml.find("<w:tblGrid>") {
            if let Some(ge_rel) = tbl_xml[gs..].find("</w:tblGrid>") {
                let ge = gs + ge_rel + "</w:tblGrid>".len();
                let grid_slice = &tbl_xml[gs..ge];
                let cols: Vec<(String, u64)> = grid_col_re
                    .captures_iter(grid_slice)
                    .map(|c| (c[0].to_string(), c[1].parse::<u64>().unwrap_or(0)))
                    .collect();
                for &di in &drop_indices {
                    if let Some((_, w)) = cols.get(di) {
                        extra_w += *w;
                    }
                }
                if !cols.is_empty() && extra_w > 0 {
                    let mut new_grid = String::from("<w:tblGrid>");
                    for (i, (raw, w)) in cols.iter().enumerate() {
                        if drop_indices.contains(&i) {
                            continue;
                        }
                        if i == 1 {
                            let new_w = w + extra_w;
                            new_grid.push_str(&raw.replace(&format!("w:w=\"{}\"", w), &format!("w:w=\"{}\"", new_w)));
                        } else {
                            new_grid.push_str(raw);
                        }
                    }
                    new_grid.push_str("</w:tblGrid>");
                    new_tbl_xml = format!("{}{}{}", &tbl_xml[..gs], new_grid, &tbl_xml[ge..]);
                }
            }
        }

        let tc_w_re = Regex::new(r#"(<w:tcW\b[^>]*w:w=")(\d+)(")"#).unwrap();
        let grid_span_re = Regex::new(r#"(<w:gridSpan\b[^>]*w:val=")(\d+)(")"#).unwrap();

        let rebuilt_tbl = tr_re
            .replace_all(&new_tbl_xml, |caps: &regex::Captures| {
                let row = &caps[0];
                let cells: Vec<&str> = tc_re.find_iter(row).map(|m| m.as_str()).collect();
                if cells.is_empty() {
                    return row.to_string();
                }
                let first_tc_start = tc_re.find(row).map(|m| m.start()).unwrap_or(0);
                let last_tc_end = tc_re.find_iter(row).last().map(|m| m.end()).unwrap_or(row.len());

                // Summary/Total row with merged cells (fewer <w:tc> than full column count)
                if cells.len() <= drop_indices.len() || cells.len() < 4 {
                    let mut adj_row = grid_span_re
                        .replace_all(row, |c: &regex::Captures| {
                            let v = c[2].parse::<usize>().unwrap_or(1);
                            let nv = v.saturating_sub(drop_indices.len()).max(1);
                            format!("{}{}{}", &c[1], nv, &c[3])
                        })
                        .to_string();
                    // Also widen the first merged cell if it has tcW
                    if extra_w > 0 && cells.len() >= 2 {
                        let first_cell_expanded = tc_w_re.replace(cells[0], |c: &regex::Captures| {
                            let old_w = c[2].parse::<u64>().unwrap_or(0);
                            format!("{}{}{}", &c[1], old_w + extra_w, &c[3])
                        });
                        adj_row = adj_row.replacen(cells[0], &first_cell_expanded, 1);
                    }
                    return adj_row;
                }

                let mut rebuilt = String::with_capacity(row.len());
                rebuilt.push_str(&row[..first_tc_start]);
                for (i, cell) in cells.iter().enumerate() {
                    if drop_indices.contains(&i) {
                        continue;
                    }
                    if i == 1 && extra_w > 0 {
                        let widened = tc_w_re.replace(cell, |c: &regex::Captures| {
                            let old_w = c[2].parse::<u64>().unwrap_or(0);
                            format!("{}{}{}", &c[1], old_w + extra_w, &c[3])
                        });
                        rebuilt.push_str(&widened);
                    } else {
                        rebuilt.push_str(cell);
                    }
                }
                rebuilt.push_str(&row[last_tc_end..]);
                rebuilt
            })
            .to_string();

        let mut out = String::with_capacity(xml.len());
        out.push_str(&xml[..tbl_start]);
        out.push_str(&rebuilt_tbl);
        out.push_str(&xml[tbl_end..]);
        out
    }
}
