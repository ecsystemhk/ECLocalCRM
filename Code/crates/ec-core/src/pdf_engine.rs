use crate::error::CrmResult;
use crate::models::{Client, CompanyProfile, Document};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const PINNED_LO_PORTABLE_VERSION: &str = "26.2.4";
pub const PINNED_LO_PORTABLE_URL: &str = "https://download.documentfoundation.org/libreoffice/portable/26.2.4/LibreOfficePortable_26.2.4_MultilingualStandard.paf.exe";
pub const PINNED_LO_PORTABLE_SHA256: &str =
    "4bde93374aef4409243505b20d16561a4628ac7591457dd01fc6e1ccf571ba65";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfConverterTierInfo {
    pub tier: u8,
    pub id: String,
    pub name: String,
    pub available: bool,
    pub executable_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfConverterDiagnostics {
    pub selected_tier_id: String,
    pub selected_tier_name: String,
    pub tiers: Vec<PdfConverterTierInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortableLibreOfficeSetupStatus {
    pub state: String,
    pub progress_pct: u8,
    pub downloaded_mb: f64,
    pub total_mb: f64,
    pub error: Option<String>,
    pub tier3_available: bool,
    pub tools_dir: String,
    pub target_dir: String,
}

#[derive(Debug, Clone)]
struct PortableLoInternal {
    state: String,
    progress_pct: u8,
    downloaded_mb: f64,
    total_mb: f64,
    error: Option<String>,
}

impl Default for PortableLoInternal {
    fn default() -> Self {
        Self {
            state: "idle".to_string(),
            progress_pct: 0,
            downloaded_mb: 0.0,
            total_mb: 213.0,
            error: None,
        }
    }
}

static PORTABLE_LO_STATE: std::sync::OnceLock<std::sync::Mutex<PortableLoInternal>> =
    std::sync::OnceLock::new();

fn portable_lo_mutex() -> &'static std::sync::Mutex<PortableLoInternal> {
    PORTABLE_LO_STATE.get_or_init(|| std::sync::Mutex::new(PortableLoInternal::default()))
}

static HEADLESS_LO_MUTEX: std::sync::OnceLock<std::sync::Mutex<()>> =
    std::sync::OnceLock::new();

fn headless_lo_mutex() -> &'static std::sync::Mutex<()> {
    HEADLESS_LO_MUTEX.get_or_init(|| std::sync::Mutex::new(()))
}

pub struct PdfConverterEngine;

impl PdfConverterEngine {
    fn find_edge_executable() -> Option<String> {
        let edge_candidates = [
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        ];
        edge_candidates
            .iter()
            .find(|p| Path::new(p).exists())
            .map(|s| (*s).to_string())
    }

    fn shared_portable_tools_candidates() -> Vec<PathBuf> {
        let mut out = Vec::new();
        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
            let p = PathBuf::from(local_app_data).join("ECLocalCRM").join("tools");
            out.push(p);
        }
        #[cfg(windows)]
        out.push(PathBuf::from(r"C:\Users\Public\ECLocalCRM\tools"));
        out
    }

    pub fn preferred_portable_tools_dir(vault_root: &Path) -> PathBuf {
        let vault_tools = vault_root.join("tools");
        let abs_vault_tools = Self::resolve_abs_path(&vault_tools);
        if abs_vault_tools.len() <= 68
            || vault_root.to_string_lossy().contains("test_mem_vault")
        {
            return vault_tools;
        }
        for cand in Self::shared_portable_tools_candidates() {
            if Self::resolve_abs_path(&cand).len() <= 72 {
                let _ = std::fs::create_dir_all(&cand);
                return cand;
            }
        }
        vault_tools
    }

    fn find_portable_libreoffice_exe(vault_root: &Path) -> Option<String> {
        let mut roots = vec![vault_root.join("tools").join("LibreOfficePortable")];
        if !vault_root.to_string_lossy().contains("test_mem_vault") {
            for cand in Self::shared_portable_tools_candidates() {
                roots.push(cand.join("LibreOfficePortable"));
            }
        }
        for root in roots {
            let prog = root.join("App").join("libreoffice").join("program");
            let exe = prog.join("soffice.exe");
            if exe.exists() {
                return Some(exe.to_string_lossy().to_string());
            }
            let cmd = prog.join("soffice.cmd");
            if cmd.exists() {
                return Some(cmd.to_string_lossy().to_string());
            }
        }
        None
    }

    pub fn detect(vault_root: impl AsRef<Path>) -> PdfConverterDiagnostics {
        let word_candidates = [
            r"C:\Program Files\Microsoft Office\root\Office16\WINWORD.EXE",
            r"C:\Program Files (x86)\Microsoft Office\root\Office16\WINWORD.EXE",
        ];
        let word_path = word_candidates
            .iter()
            .find(|p| Path::new(p).exists())
            .map(|s| s.to_string());

        let sys_lo_candidates = [
            r"C:\Program Files\LibreOffice\program\soffice.exe",
            r"C:\Program Files (x86)\LibreOffice\program\soffice.exe",
        ];
        let sys_lo_path = sys_lo_candidates
            .iter()
            .find(|p| Path::new(p).exists())
            .map(|s| s.to_string());

        let portable_lo_path = Self::find_portable_libreoffice_exe(vault_root.as_ref());

        let edge_path = Self::find_edge_executable()
            .or_else(|| Some("built-in-pdf14-engine".to_string()));

        let tiers = vec![
            PdfConverterTierInfo {
                tier: 1,
                id: "ms_word_com".to_string(),
                name: "Tier 1: Microsoft Word COM Automation".to_string(),
                available: word_path.is_some(),
                executable_path: word_path,
            },
            PdfConverterTierInfo {
                tier: 2,
                id: "system_libreoffice".to_string(),
                name: "Tier 2: System LibreOffice Headless CLI".to_string(),
                available: sys_lo_path.is_some(),
                executable_path: sys_lo_path,
            },
            PdfConverterTierInfo {
                tier: 3,
                id: "portable_libreoffice".to_string(),
                name: "Tier 3: Local LibreOffice Portable".to_string(),
                available: portable_lo_path.is_some(),
                executable_path: portable_lo_path,
            },
            PdfConverterTierInfo {
                tier: 4,
                id: "builtin_fallback".to_string(),
                name: "Tier 4: Built-in WebView2 / Native PDF Engine".to_string(),
                available: true,
                executable_path: edge_path,
            },
        ];

        let selected = tiers
            .iter()
            .find(|t| t.available)
            .cloned()
            .unwrap_or_else(|| tiers[3].clone());

        PdfConverterDiagnostics {
            selected_tier_id: selected.id,
            selected_tier_name: selected.name,
            tiers,
        }
    }

    /// Compiles a `.docx` to `.pdf` using the smart 4-tier pipeline in priority order (Tier 1 -> 2 -> 3 -> 4),
    /// returning the exact tier ID that produced the PDF.
    pub fn compile_to_pdf(
        vault_root: impl AsRef<Path>,
        docx_path: impl AsRef<Path>,
        pdf_path: impl AsRef<Path>,
        company: &CompanyProfile,
        client: &Client,
        doc: &Document,
    ) -> CrmResult<String> {
        Self::compile_to_pdf_with_tier(vault_root, docx_path, pdf_path, company, client, doc, None)
    }

    /// Compiles a `.docx` to `.pdf` using a specific requested tier (or `"auto"` / `None` for Tier 1 -> 2 -> 3 -> 4 fallback).
    pub fn compile_to_pdf_with_tier(
        vault_root: impl AsRef<Path>,
        docx_path: impl AsRef<Path>,
        pdf_path: impl AsRef<Path>,
        company: &CompanyProfile,
        client: &Client,
        doc: &Document,
        preferred_tier: Option<&str>,
    ) -> CrmResult<String> {
        if let Some(parent) = pdf_path.as_ref().parent() {
            std::fs::create_dir_all(parent)?;
        }

        let diag = Self::detect(vault_root.as_ref());
        let pref = preferred_tier.unwrap_or("auto").trim();

        let try_order: Vec<&str> = match pref {
            "ms_word_com" => vec!["ms_word_com", "builtin_fallback"],
            "system_libreoffice" => vec!["system_libreoffice", "builtin_fallback"],
            "portable_libreoffice" => vec!["portable_libreoffice", "builtin_fallback"],
            "builtin_fallback" => vec!["builtin_fallback"],
            _ => vec![
                "ms_word_com",
                "system_libreoffice",
                "portable_libreoffice",
                "builtin_fallback",
            ],
        };

        for tier_id in try_order {
            match tier_id {
                "ms_word_com" => {
                    if diag.tiers.iter().any(|x| x.id == "ms_word_com" && x.available)
                        && Self::try_word_com_pdf(docx_path.as_ref(), pdf_path.as_ref())
                    {
                        return Ok("ms_word_com".to_string());
                    }
                }
                "system_libreoffice" | "portable_libreoffice" => {
                    if let Some(t) = diag.tiers.iter().find(|x| x.id == tier_id && x.available) {
                        if let Some(ref soffice) = t.executable_path {
                            if Self::try_libreoffice_pdf(soffice, docx_path.as_ref(), pdf_path.as_ref()) {
                                return Ok(tier_id.to_string());
                            }
                        }
                    }
                }
                "builtin_fallback" => {
                    Self::compile_tier4_fallback(
                        vault_root.as_ref(),
                        pdf_path.as_ref(),
                        company,
                        client,
                        doc,
                    )?;
                    return Ok("builtin_fallback".to_string());
                }
                _ => {}
            }
        }

        Self::compile_tier4_fallback(vault_root.as_ref(), pdf_path.as_ref(), company, client, doc)?;
        Ok("builtin_fallback".to_string())
    }

    fn compile_tier4_fallback(
        vault_root: &Path,
        pdf_path: &Path,
        company: &CompanyProfile,
        client: &Client,
        doc: &Document,
    ) -> CrmResult<()> {
        if let Some(edge_exe) = Self::find_edge_executable() {
            if Self::try_edge_html_pdf(&edge_exe, vault_root, pdf_path, company, client, doc) {
                return Ok(());
            }
        }
        Self::write_builtin_pdf(pdf_path, company, client, doc)
    }

    fn try_edge_html_pdf(
        edge_exe: &str,
        vault_root: &Path,
        pdf_path: &Path,
        company: &CompanyProfile,
        client: &Client,
        doc: &Document,
    ) -> bool {
        let short_id = &uuid::Uuid::new_v4().simple().to_string()[..12];
        let tmp_dir = vault_root.join("staging").join(format!("e_{}", short_id));
        let ud_dir = std::env::temp_dir().join(format!("ec_ud_{}", short_id));
        if std::fs::create_dir_all(&tmp_dir).is_err() || std::fs::create_dir_all(&ud_dir).is_err() {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            let _ = std::fs::remove_dir_all(&ud_dir);
            return false;
        }

        let html_path = tmp_dir.join("p.html");
        let html_content = Self::build_tier4_html(company, client, doc);
        if std::fs::write(&html_path, html_content.as_bytes()).is_err() {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            let _ = std::fs::remove_dir_all(&ud_dir);
            return false;
        }

        let abs_pdf = Self::resolve_abs_path(pdf_path);
        let abs_html = Self::resolve_abs_path(&html_path);
        let abs_ud = Self::resolve_abs_path(&ud_dir);
        let file_uri = format!("file:///{}", abs_html.replace('\\', "/").trim_start_matches('/'));

        let mut cmd = Command::new(edge_exe);
        cmd.args([
            "--headless=new",
            "--disable-gpu",
            "--no-first-run",
            "--no-default-browser-check",
            "--no-pdf-header-footer",
            "--log-level=3",
            &format!("--user-data-dir={}", abs_ud),
            &format!("--print-to-pdf={}", abs_pdf),
            &file_uri,
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let ok = cmd
            .status()
            .map(|s| {
                s.success()
                    && pdf_path.exists()
                    && std::fs::metadata(pdf_path).map(|m| m.len() > 200).unwrap_or(false)
            })
            .unwrap_or(false);

        let _ = std::fs::remove_dir_all(&tmp_dir);
        let _ = std::fs::remove_dir_all(&ud_dir);
        ok
    }

    fn resolve_abs_path(path: &Path) -> String {
        if let Some(parent) = path.parent() {
            let canon_parent = std::fs::canonicalize(parent)
                .unwrap_or_else(|_| {
                    if parent.is_absolute() {
                        parent.to_path_buf()
                    } else {
                        std::env::current_dir()
                            .map(|cwd| cwd.join(parent))
                            .unwrap_or_else(|_| parent.to_path_buf())
                    }
                })
                .to_string_lossy()
                .replace(r"\\?\", "");
            let fname = path
                .file_name()
                .map(|f| f.to_string_lossy().to_string())
                .unwrap_or_default();
            if fname.is_empty() {
                canon_parent
            } else {
                format!("{}\\{}", canon_parent.trim_end_matches(['\\', '/']), fname)
            }
        } else {
            std::fs::canonicalize(path)
                .unwrap_or_else(|_| path.to_path_buf())
                .to_string_lossy()
                .replace(r"\\?\", "")
        }
    }

    fn html_escape(s: &str) -> String {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&#39;")
    }

    fn format_decimal_2dp(val: Decimal) -> String {
        let rounded = val.round_dp(2);
        let neg = rounded.is_sign_negative();
        let abs_str = format!("{:.2}", rounded.abs());
        let (int_part, frac_part) = abs_str.split_once('.').unwrap_or((&abs_str, "00"));
        let mut grouped = String::with_capacity(int_part.len() + 4);
        for (idx, ch) in int_part.chars().rev().enumerate() {
            if idx > 0 && idx % 3 == 0 {
                grouped.push(',');
            }
            grouped.push(ch);
        }
        let int_formatted: String = grouped.chars().rev().collect();
        if neg {
            format!("-{}.{}", int_formatted, frac_part)
        } else {
            format!("{}.{}", int_formatted, frac_part)
        }
    }

    pub fn encode_base64(bytes: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
        for chunk in bytes.chunks(3) {
            let b0 = chunk[0] as usize;
            let b1 = if chunk.len() > 1 { chunk[1] as usize } else { 0 };
            let b2 = if chunk.len() > 2 { chunk[2] as usize } else { 0 };
            out.push(TABLE[b0 >> 2] as char);
            out.push(TABLE[((b0 & 3) << 4) | (b1 >> 4)] as char);
            out.push(if chunk.len() > 1 {
                TABLE[((b1 & 15) << 2) | (b2 >> 6)] as char
            } else {
                '='
            });
            out.push(if chunk.len() > 2 {
                TABLE[b2 & 63] as char
            } else {
                '='
            });
        }
        out
    }

    fn load_logo_data_uri(logo_path: Option<&str>) -> Option<String> {
        let raw = logo_path.map(str::trim).filter(|s| !s.is_empty())?;
        let path = Path::new(raw);
        let meta = std::fs::metadata(path).ok()?;
        if !meta.is_file() || meta.len() > 2 * 1024 * 1024 {
            return None;
        }
        let bytes = std::fs::read(path).ok()?;
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let mime = match ext.as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "webp" => "image/webp",
            "svg" => "image/svg+xml",
            _ => return None,
        };
        Some(format!("data:{};base64,{}", mime, Self::encode_base64(&bytes)))
    }

    fn format_trimmed_decimal_html(value: Decimal) -> String {
        let norm = value.normalize();
        if norm.is_zero() {
            return "0".to_string();
        }
        let s = norm.to_string();
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s
        }
    }

    fn format_rich_text_html(raw: &str, indent_sub_items: bool) -> String {
        let mut out = Vec::new();
        for line in raw.lines() {
            let trimmed = line.trim();
            let mut html_line = String::new();
            let mut rest = line;
            let mut bold = false;
            while let Some(pos) = rest.find("**") {
                let (before, after) = rest.split_at(pos);
                let escaped = Self::html_escape(before);
                if bold {
                    html_line.push_str(&format!("<strong>{}</strong>", escaped));
                } else {
                    html_line.push_str(&escaped);
                }
                bold = !bold;
                rest = &after[2..];
            }
            let escaped = Self::html_escape(rest);
            if bold {
                html_line.push_str(&format!("<strong>{}</strong>", escaped));
            } else {
                html_line.push_str(&escaped);
            }

            let is_sub = indent_sub_items
                && (trimmed.starts_with("• ")
                    || trimmed.starts_with("- ")
                    || (trimmed.len() >= 3
                        && trimmed.as_bytes()[0].is_ascii_alphabetic()
                        && matches!(trimmed.as_bytes()[1], b'.' | b')')
                        && trimmed.as_bytes()[2] == b' '));
            if is_sub {
                out.push(format!(r#"<div style="padding-left:16px;">{}</div>"#, html_line));
            } else {
                out.push(format!(r#"<div>{}</div>"#, html_line));
            }
        }
        out.join("")
    }

    fn format_contact_block_html(raw: &str) -> String {
        let mut lines_html = Vec::new();
        for (idx, line) in raw.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(colon) = trimmed.find(':').or_else(|| trimmed.find('：')) {
                let c_len = trimmed[colon..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
                let prefix_only = trimmed[..colon].trim();
                let label = trimmed[..colon + c_len].trim();
                let value = trimmed[colon + c_len..].trim();
                if (prefix_only.eq_ignore_ascii_case("Email") || prefix_only == "電郵") && !value.is_empty() {
                    lines_html.push(format!(
                        r#"<div>{} <span style="color:#0563c1;text-decoration:underline;">{}</span></div>"#,
                        Self::html_escape(label),
                        Self::html_escape(value)
                    ));
                    continue;
                }
            }
            if idx == 0 {
                lines_html.push(format!(r#"<div class="client-name">{}</div>"#, Self::html_escape(trimmed)));
            } else {
                lines_html.push(format!(r#"<div class="sub">{}</div>"#, Self::html_escape(trimmed)));
            }
        }
        lines_html.join("")
    }

    fn build_tier4_html(
        company: &CompanyProfile,
        client: &Client,
        doc: &Document,
    ) -> String {
        let logo_html = Self::load_logo_data_uri(company.logo_path.as_deref())
            .map(|uri| {
                format!(
                    r#"<img src="{}" alt="Logo" style="max-height:54px;max-width:180px;object-fit:contain;margin-bottom:6px;" />"#,
                    uri
                )
            })
            .unwrap_or_default();

        let mut company_lines = Vec::new();
        if !company.company_name_tc.trim().is_empty() {
            company_lines.push(format!(
                r#"<div class="co-name-tc">{}</div>"#,
                Self::html_escape(company.company_name_tc.trim())
            ));
        }
        if !company.company_name_en.trim().is_empty() {
            company_lines.push(format!(
                r#"<div class="co-name-en">{}</div>"#,
                Self::html_escape(company.company_name_en.trim())
            ));
        }
        if !company.br_number.trim().is_empty() {
            company_lines.push(format!(
                r#"<div class="co-meta">BR / Reg No: {}</div>"#,
                Self::html_escape(company.br_number.trim())
            ));
        }
        if !company.address_tc.trim().is_empty() {
            company_lines.push(format!(
                r#"<div class="co-meta">{}</div>"#,
                Self::html_escape(company.address_tc.trim())
            ));
        }
        if !company.address_en.trim().is_empty() {
            company_lines.push(format!(
                r#"<div class="co-meta">{}</div>"#,
                Self::html_escape(company.address_en.trim())
            ));
        }
        let contact_parts: Vec<String> = [
            (!company.email.trim().is_empty()).then(|| company.email.trim().to_string()),
            (!company.phone.trim().is_empty()).then(|| format!("Tel: {}", company.phone.trim())),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !contact_parts.is_empty() {
            company_lines.push(format!(
                r#"<div class="co-meta">{}</div>"#,
                Self::html_escape(&contact_parts.join("  |  "))
            ));
        }

        let mut rows_html = String::new();
        let mut total_mandays = Decimal::ZERO;
        for (idx, item) in doc.items.iter().enumerate() {
            if doc.manday_table_mode {
                total_mandays += item.quantity;
            }
            let desc_html = Self::format_rich_text_html(&item.description, doc.manday_table_mode);
            let code_prefix = item
                .item_code
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|c| {
                    format!(
                        r#"<span class="item-code">[{}]</span> "#,
                        Self::html_escape(c)
                    )
                })
                .unwrap_or_default();

            if doc.manday_table_mode {
                let qty_cell = if item.quantity.is_zero() {
                    String::new()
                } else {
                    Self::format_trimmed_decimal_html(item.quantity)
                };
                let idx_cell = if item.quantity.is_zero() && item.item_code.is_none() {
                    String::new()
                } else {
                    format!("{}", idx + 1)
                };
                rows_html.push_str(&format!(
                    r#"<tr>
                        <td class="num col-idx">{}</td>
                        <td class="col-desc">{}{}</td>
                        <td class="num col-amt">{}</td>
                    </tr>"#,
                    idx_cell,
                    code_prefix,
                    desc_html,
                    qty_cell,
                ));
            } else if doc.hide_qty_price {
                rows_html.push_str(&format!(
                    r#"<tr>
                        <td class="num col-idx">{}</td>
                        <td class="col-desc">{}{}</td>
                        <td class="num col-amt">{}</td>
                    </tr>"#,
                    idx + 1,
                    code_prefix,
                    desc_html,
                    Self::format_decimal_2dp(item.line_total),
                ));
            } else {
                rows_html.push_str(&format!(
                    r#"<tr>
                        <td class="num col-idx">{}</td>
                        <td class="col-desc">{}{}</td>
                        <td class="num col-qty">{} {}</td>
                        <td class="num col-price">{}</td>
                        <td class="num col-amt">{}</td>
                    </tr>"#,
                    idx + 1,
                    code_prefix,
                    desc_html,
                    Self::format_decimal_2dp(item.quantity),
                    Self::html_escape(&item.unit),
                    Self::format_decimal_2dp(item.unit_price),
                    Self::format_decimal_2dp(item.line_total),
                ));
            }
        }

        let table_head = if doc.manday_table_mode {
            r#"<tr>
                    <th class="num col-idx">Item</th>
                    <th class="col-desc">Description</th>
                    <th class="num col-amt">Man-Day</th>
                </tr>"#
                .to_string()
        } else if doc.hide_qty_price {
            format!(
                r#"<tr>
                    <th class="num col-idx">#</th>
                    <th class="col-desc">Description</th>
                    <th class="num col-amt">Amount ({})</th>
                </tr>"#,
                Self::html_escape(&doc.currency)
            )
        } else {
            format!(
                r#"<tr>
                    <th class="num col-idx">#</th>
                    <th class="col-desc">Description</th>
                    <th class="num col-qty">Qty</th>
                    <th class="num col-price">Unit Price</th>
                    <th class="num col-amt">Amount ({})</th>
                </tr>"#,
                Self::html_escape(&doc.currency)
            )
        };

        let discount_caption = doc
            .discount_label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Discount");

        let discount_row = if doc.discount_amount > Decimal::ZERO {
            format!(
                r#"<tr>
                    <td class="tot-label">{}</td>
                    <td class="tot-val">{} -{}</td>
                </tr>"#,
                Self::html_escape(discount_caption),
                Self::html_escape(&doc.currency),
                Self::format_decimal_2dp(doc.discount_amount)
            )
        } else {
            String::new()
        };

        let totals_rows_html = if doc.manday_table_mode {
            let cur = Self::html_escape(&doc.currency);
            let days_str = Self::format_trimmed_decimal_html(total_mandays);
            let sub_str = Self::format_decimal_2dp(doc.subtotal);
            let tot_str = Self::format_decimal_2dp(doc.total_amount);
            let disc_html = if doc.discount_amount > Decimal::ZERO {
                format!(
                    r#"<tr>
        <td class="tot-label">{}</td>
        <td class="tot-val">-{} {}</td>
      </tr>"#,
                    Self::html_escape(discount_caption),
                    cur,
                    Self::format_decimal_2dp(doc.discount_amount)
                )
            } else {
                String::new()
            };
            let grand_lbl = if doc.discount_amount > Decimal::ZERO {
                format!("Total Amount After Discount ({})", cur)
            } else {
                format!("Total Amount ({})", cur)
            };
            let amt_row = if doc.discount_amount > Decimal::ZERO {
                format!(
                    r#"<tr>
        <td class="tot-label">Total Amount ({})</td>
        <td class="tot-val">{} {}</td>
      </tr>"#,
                    cur, cur, sub_str
                )
            } else {
                String::new()
            };
            format!(
                r#"<tr>
        <td class="tot-label">Total (Man-Day)</td>
        <td class="tot-val">{}</td>
      </tr>
      {}
      {}
      <tr class="grand">
        <td class="tot-label">{}</td>
        <td class="tot-val">{} {}</td>
      </tr>"#,
                days_str, amt_row, disc_html, grand_lbl, cur, tot_str
            )
        } else {
            let cur = Self::html_escape(&doc.currency);
            format!(
                r#"<tr>
        <td class="tot-label">Subtotal</td>
        <td class="tot-val">{cur} {sub}</td>
      </tr>
      {disc}
      <tr class="grand">
        <td class="tot-label">Grand Total</td>
        <td class="tot-val">{cur} {grand}</td>
      </tr>"#,
                cur = cur,
                sub = Self::format_decimal_2dp(doc.subtotal),
                disc = discount_row,
                grand = Self::format_decimal_2dp(doc.total_amount),
            )
        };

        let mut footer_blocks = Vec::new();
        if let Some(notes) = doc.notes.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            footer_blocks.push(format!(
                r#"<div class="foot-box"><div class="foot-title">Notes</div><div class="foot-text">{}</div></div>"#,
                Self::html_escape(notes).replace('\n', "<br/>")
            ));
        }
        if let Some(tc) = doc
            .terms_conditions
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            footer_blocks.push(format!(
                r#"<div class="foot-box"><div class="foot-title">Terms &amp; Conditions</div><div class="foot-text">{}</div></div>"#,
                Self::html_escape(tc).replace('\n', "<br/>")
            ));
        }
        if let Some(img_uri) = doc
            .appendix_image_data
            .as_deref()
            .map(str::trim)
            .filter(|s| s.starts_with("data:image/"))
        {
            let app_title = doc
                .appendix_title
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("Remarks / Appendix");
            footer_blocks.push(format!(
                r#"<div class="foot-box"><div class="foot-title">{}</div><div style="margin-top:6px;"><img src="{}" alt="Appendix" style="max-width:100%;max-height:680px;object-fit:contain;" /></div></div>"#,
                Self::html_escape(app_title),
                Self::html_escape(img_uri)
            ));
        }

        let mut bank_lines = Vec::new();
        if !company.bank_name.trim().is_empty() || !company.bank_account_no.trim().is_empty() {
            bank_lines.push(format!(
                "Bank: {}  {}",
                company.bank_name.trim(),
                company.bank_account_no.trim()
            ));
        }
        if !company.bank_account_name.trim().is_empty() {
            bank_lines.push(format!("Account Name: {}", company.bank_account_name.trim()));
        }
        if !company.fps_id.trim().is_empty() {
            bank_lines.push(format!("FPS ID: {}", company.fps_id.trim()));
        }
        if !company.payment_instructions_en.trim().is_empty() {
            bank_lines.push(company.payment_instructions_en.trim().to_string());
        }
        if !company.payment_instructions_tc.trim().is_empty() {
            bank_lines.push(company.payment_instructions_tc.trim().to_string());
        }
        if !bank_lines.is_empty() {
            footer_blocks.push(format!(
                r#"<div class="foot-box"><div class="foot-title">Payment Information</div><div class="foot-text">{}</div></div>"#,
                Self::html_escape(&bank_lines.join("\n")).replace('\n', "<br/>")
            ));
        }

        let due_html = doc
            .due_date
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|d| {
                format!(
                    r#"<div><span class="lbl">Due Date:</span> <span class="mono">{}</span></div>"#,
                    Self::html_escape(d)
                )
            })
            .unwrap_or_default();

        let ref_html = doc
            .reference
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|r| {
                format!(
                    r#"<div><span class="lbl">Reference:</span> <span class="mono">{}</span></div>"#,
                    Self::html_escape(r)
                )
            })
            .unwrap_or_default();

        let contact_html = client
            .contact_person
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|c| format!(r#"<div class="sub">Attn: {}</div>"#, Self::html_escape(c)))
            .unwrap_or_default();

        let addr_html = client
            .billing_address
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|a| {
                format!(
                    r#"<div class="sub">{}</div>"#,
                    Self::html_escape(a).replace('\n', "<br/>")
                )
            })
            .unwrap_or_default();

        let is_quotation_prepared = doc.doc_type.eq_ignore_ascii_case("Quotation")
            && (doc
                .prepared_for
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .is_some()
                || doc
                    .prepared_by
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .is_some()
                || !company.prepared_by_name.trim().is_empty());

        let bill_grid_html = if is_quotation_prepared {
            let prep_for_text = doc
                .prepared_for
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| {
                    let mut lines = Vec::new();
                    if let Some(cp) = client.contact_person.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                        lines.push(cp.to_string());
                    }
                    lines.push(client.company_name.clone());
                    if let Some(addr) = client.billing_address.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                        lines.push(addr.to_string());
                    }
                    if let Some(ph) = client.phone.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                        lines.push(format!("Tel: {}", ph));
                    }
                    if let Some(em) = client.email.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                        lines.push(format!("Email: {}", em));
                    }
                    lines.join("\n")
                });
            let prep_by_text = doc
                .prepared_by
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| {
                    let mut lines = Vec::new();
                    if !company.prepared_by_name.trim().is_empty() {
                        lines.push(company.prepared_by_name.trim().to_string());
                    }
                    if !company.prepared_by_title.trim().is_empty() {
                        lines.push(company.prepared_by_title.trim().to_string());
                    }
                    if !company.company_name_en.trim().is_empty() {
                        lines.push(company.company_name_en.trim().to_string());
                    }
                    let phone = if !company.prepared_by_phone.trim().is_empty() {
                        company.prepared_by_phone.trim()
                    } else {
                        company.phone.trim()
                    };
                    if !phone.is_empty() {
                        lines.push(format!("Tel: {}", phone));
                    }
                    let email = if !company.prepared_by_email.trim().is_empty() {
                        company.prepared_by_email.trim()
                    } else {
                        company.email.trim()
                    };
                    if !email.is_empty() {
                        lines.push(format!("Email: {}", email));
                    }
                    lines.join("\n")
                });
            format!(
                r#"<div class="bill-grid">
    <div style="flex:1;padding-right:12px;">
      <div class="bill-title">Prepared For</div>
      {prep_for}
    </div>
    <div style="flex:1;padding-left:12px;">
      <div class="bill-title">Prepared By</div>
      {prep_by}
      <div style="margin-top:6px;">{ref_html}</div>
    </div>
  </div>"#,
                prep_for = Self::format_contact_block_html(&prep_for_text),
                prep_by = Self::format_contact_block_html(&prep_by_text),
                ref_html = ref_html,
            )
        } else {
            format!(
                r#"<div class="bill-grid">
    <div>
      <div class="bill-title">Bill To</div>
      <div class="client-name">{client_name}</div>
      {contact_html}
      {addr_html}
    </div>
    <div style="text-align:right;">
      {ref_html}
    </div>
  </div>"#,
                client_name = Self::html_escape(&client.company_name),
                contact_html = contact_html,
                addr_html = addr_html,
                ref_html = ref_html,
            )
        };

        format!(
            r#"<!DOCTYPE html>
<html lang="zh-HK">
<head>
<meta charset="utf-8" />
<style>
  @page {{ size: A4; margin: 14mm 15mm; }}
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0;
    padding: 0;
    color: #0f172a;
    font-family: 'Segoe UI', 'Microsoft JhengHei', 'PingFang HK', 'Noto Sans TC', sans-serif;
    font-size: 10.5pt;
    line-height: 1.45;
  }}
  .header {{
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    border-bottom: 2px solid #2563eb;
    padding-bottom: 12px;
    margin-bottom: 16px;
    gap: 16px;
  }}
  .co-name-tc {{ font-size: 13pt; font-weight: 700; color: #0f172a; }}
  .co-name-en {{ font-size: 12pt; font-weight: 700; color: #1e293b; }}
  .co-meta {{ font-size: 8.8pt; color: #475569; margin-top: 2px; }}
  .doc-badge-col {{ text-align: right; min-width: 210px; }}
  .doc-type {{
    display: inline-block;
    font-size: 15pt;
    font-weight: 800;
    letter-spacing: 0.06em;
    color: #1d4ed8;
    text-transform: uppercase;
  }}
  .doc-meta {{ margin-top: 6px; font-size: 9.2pt; color: #334155; }}
  .doc-meta .lbl {{ color: #64748b; }}
  .mono {{ font-family: 'Consolas', 'Courier New', monospace; font-variant-numeric: tabular-nums; }}
  .bill-grid {{
    display: flex;
    justify-content: space-between;
    background: #f8fafc;
    border: 1px solid #e2e8f0;
    border-left: 4px solid #2563eb;
    border-radius: 6px;
    padding: 10px 14px;
    margin-bottom: 16px;
    gap: 16px;
  }}
  .bill-title {{ font-size: 8pt; font-weight: 700; text-transform: uppercase; color: #64748b; letter-spacing: 0.05em; margin-bottom: 4px; }}
  .client-name {{ font-size: 11pt; font-weight: 700; color: #0f172a; }}
  .sub {{ font-size: 9pt; color: #475569; margin-top: 2px; }}
  table.items {{
    width: 100%;
    border-collapse: collapse;
    margin-bottom: 14px;
  }}
  table.items th {{
    background: #f1f5f9;
    border-top: 1px solid #cbd5e1;
    border-bottom: 1px solid #cbd5e1;
    padding: 7px 8px;
    font-size: 8.8pt;
    font-weight: 700;
    color: #334155;
    text-align: left;
  }}
  table.items td {{
    border-bottom: 1px solid #e2e8f0;
    padding: 8px;
    vertical-align: top;
    font-size: 9.5pt;
  }}
  table.items .num {{ text-align: right; font-family: 'Consolas', 'Courier New', monospace; font-variant-numeric: tabular-nums; white-space: nowrap; }}
  table.items .col-idx {{ width: 32px; text-align: center; color: #64748b; }}
  table.items .col-desc {{ width: auto; word-break: break-word; }}
  table.items .col-qty {{ width: 88px; }}
  table.items .col-price {{ width: 98px; }}
  table.items .col-amt {{ width: 110px; font-weight: 600; }}
  .item-code {{ font-family: 'Consolas', monospace; font-size: 8.5pt; color: #1d4ed8; font-weight: 600; }}
  .totals-wrap {{ display: flex; justify-content: flex-end; margin-bottom: 18px; }}
  table.totals {{ width: 280px; border-collapse: collapse; }}
  table.totals td {{ padding: 5px 8px; font-size: 9.8pt; }}
  table.totals .tot-label {{ color: #475569; text-align: left; }}
  table.totals .tot-val {{ text-align: right; font-family: 'Consolas', 'Courier New', monospace; font-variant-numeric: tabular-nums; }}
  table.totals tr.grand td {{
    border-top: 2px solid #2563eb;
    border-bottom: 2px solid #2563eb;
    background: #eff6ff;
    color: #1e3a8a;
    font-weight: 800;
    font-size: 11pt;
    padding: 7px 8px;
  }}
  .foot-box {{
    margin-top: 10px;
    padding-top: 8px;
    border-top: 1px solid #e2e8f0;
    page-break-inside: avoid;
  }}
  .foot-title {{ font-size: 8.5pt; font-weight: 700; text-transform: uppercase; color: #475569; margin-bottom: 3px; }}
  .foot-text {{ font-size: 9pt; color: #334155; }}
</style>
</head>
<body>
  <div class="header">
    <div>
      {logo_html}
      {company_block}
    </div>
    <div class="doc-badge-col">
      <div class="doc-type">{doc_type}</div>
      <div class="doc-meta">
        <div><span class="lbl">No.:</span> <span class="mono"><strong>{doc_no}</strong></span></div>
        <div><span class="lbl">Issue Date:</span> <span class="mono">{issue_date}</span></div>
        {due_html}
        <div><span class="lbl">Customer No.:</span> <span class="mono">{cust_no}</span></div>
      </div>
    </div>
  </div>

  {bill_grid_html}

  <table class="items">
    <thead>{table_head}</thead>
    <tbody>{rows_html}</tbody>
  </table>

  <div class="totals-wrap">
    <table class="totals">
      {totals_rows_html}
    </table>
  </div>

  {footer_html}
</body>
</html>"#,
            logo_html = logo_html,
            company_block = company_lines.join("\n"),
            doc_type = Self::html_escape(&doc.doc_type),
            doc_no = Self::html_escape(&doc.doc_number),
            issue_date = Self::html_escape(&doc.issue_date),
            due_html = due_html,
            cust_no = Self::html_escape(client.customer_no.as_deref().unwrap_or("-")),
            bill_grid_html = bill_grid_html,
            table_head = table_head,
            rows_html = rows_html,
            totals_rows_html = totals_rows_html,
            footer_html = footer_blocks.join("\n"),
        )
    }

    /// Encodes a filesystem path as a percent-escaped `file:///` URI suitable for LibreOffice `-env:UserInstallation`.
    pub fn path_to_file_uri(path: &Path) -> String {
        let abs = Self::resolve_abs_path(path).replace('\\', "/");
        let mut encoded = String::with_capacity(abs.len() + 16);
        for b in abs.trim_start_matches('/').bytes() {
            match b {
                b'A'..=b'Z'
                | b'a'..=b'z'
                | b'0'..=b'9'
                | b'-'
                | b'_'
                | b'.'
                | b'~'
                | b'/'
                | b':' => encoded.push(b as char),
                _ => encoded.push_str(&format!("%{:02X}", b)),
            }
        }
        format!("file:///{}", encoded)
    }

    fn build_portable_lo_gui_args(port_soffice: &str, clean_path: &str) -> Vec<String> {
        // <LibreOfficePortable>\App\libreoffice\program\soffice.exe -> 4 parents up is <LibreOfficePortable>
        if let Some(lo_root) = Path::new(port_soffice)
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
        {
            let settings_dir = lo_root.join("Data").join("settings");
            let _ = std::fs::create_dir_all(&settings_dir);
            let env_arg = format!(
                "-env:UserInstallation={}",
                Self::path_to_file_uri(&settings_dir)
            );
            return vec![env_arg, "-o".to_string(), clean_path.to_string()];
        }
        vec!["-o".to_string(), clean_path.to_string()]
    }

    /// Resolves the command and arguments needed to open an Office document or `.dotx`/`.dot`/`.ott` template
    /// directly for editing, falling back to Tier 3 LibreOffice Portable when Tier 1/2 are absent.
    pub fn resolve_office_open_command(
        diag: &PdfConverterDiagnostics,
        target_path: &Path,
    ) -> Option<(String, Vec<String>)> {
        let ext = target_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let is_word_template = matches!(ext.as_str(), "dotx" | "dot" | "dotm" | "ott");
        let is_office_doc = matches!(
            ext.as_str(),
            "docx"
                | "doc"
                | "docm"
                | "odt"
                | "rtf"
                | "xlsx"
                | "xls"
                | "ods"
                | "pptx"
                | "ppt"
                | "odp"
        );
        if !is_word_template && !is_office_doc {
            return None;
        }

        let clean_path = Self::resolve_abs_path(target_path);

        let tier1_word = diag
            .tiers
            .iter()
            .find(|t| t.id == "ms_word_com" && t.available)
            .and_then(|t| t.executable_path.as_deref());
        let tier2_sys_lo = diag
            .tiers
            .iter()
            .find(|t| t.id == "system_libreoffice" && t.available)
            .and_then(|t| t.executable_path.as_deref());
        let tier3_port_lo = diag
            .tiers
            .iter()
            .find(|t| t.id == "portable_libreoffice" && t.available)
            .and_then(|t| t.executable_path.as_deref());

        if is_word_template {
            if ext != "ott" {
                if let Some(winword) = tier1_word {
                    return Some((winword.to_string(), vec![clean_path]));
                }
            }
            if let Some(sys_soffice) = tier2_sys_lo {
                return Some((sys_soffice.to_string(), vec!["-o".to_string(), clean_path]));
            }
            if let Some(port_soffice) = tier3_port_lo {
                let args = Self::build_portable_lo_gui_args(port_soffice, &clean_path);
                return Some((port_soffice.to_string(), args));
            }
            return None;
        }

        if tier1_word.is_some() || tier2_sys_lo.is_some() {
            return None;
        }

        if let Some(port_soffice) = tier3_port_lo {
            let args = Self::build_portable_lo_gui_args(port_soffice, &clean_path);
            return Some((port_soffice.to_string(), args));
        }

        None
    }

    /// Launches the resolved Office/LibreOffice editor process for `target_path` without hiding its GUI window.
    pub fn try_open_office_document(vault_root: &Path, target_path: &Path) -> bool {
        let diag = Self::detect(vault_root);
        let Some((program, args)) = Self::resolve_office_open_command(&diag, target_path) else {
            return false;
        };
        let lower = program.to_ascii_lowercase();
        if lower.ends_with(".cmd") || lower.ends_with(".bat") {
            let mut cmd = Command::new("cmd.exe");
            cmd.arg("/c").arg(&program).args(&args);
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);
            cmd.spawn().is_ok()
        } else {
            Command::new(&program).args(&args).spawn().is_ok()
        }
    }

    pub fn try_libreoffice_pdf(soffice: &str, docx_path: &Path, pdf_path: &Path) -> bool {
        let out_dir = match pdf_path.parent() {
            Some(d) => d,
            None => return false,
        };
        let _hl_guard = headless_lo_mutex()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let hl_profile = std::env::temp_dir().join(format!("ec_lo_hl_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&hl_profile);
        let env_arg = format!("-env:UserInstallation={}", Self::path_to_file_uri(&hl_profile));

        let mut cmd = if soffice.to_lowercase().ends_with(".cmd")
            || soffice.to_lowercase().ends_with(".bat")
        {
            let mut c = Command::new("cmd.exe");
            c.args([
                "/c",
                soffice,
                &env_arg,
                "--headless",
                "--convert-to",
                "pdf",
                "--outdir",
                &out_dir.to_string_lossy(),
                &docx_path.to_string_lossy(),
            ]);
            c
        } else {
            let mut c = Command::new(soffice);
            c.args([
                &env_arg,
                "--headless",
                "--convert-to",
                "pdf",
                "--outdir",
                &out_dir.to_string_lossy(),
                &docx_path.to_string_lossy(),
            ]);
            c
        };
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        if let Ok(s) = cmd.status() {
            if s.success() {
                let expected_lo_out = out_dir.join(
                    PathBuf::from(docx_path.file_stem().unwrap_or_default()).with_extension("pdf"),
                );
                if expected_lo_out.exists() && expected_lo_out != pdf_path {
                    let _ = std::fs::rename(&expected_lo_out, pdf_path);
                }
                return pdf_path.exists();
            }
        }
        false
    }

    pub fn try_word_com_pdf(docx_path: &Path, pdf_path: &Path) -> bool {
        let abs_docx = std::fs::canonicalize(docx_path)
            .unwrap_or_else(|_| docx_path.to_path_buf())
            .to_string_lossy()
            .replace(r"\\?\", "");
        let abs_pdf = if let Some(parent) = pdf_path.parent() {
            let canon_parent = std::fs::canonicalize(parent)
                .unwrap_or_else(|_| parent.to_path_buf())
                .to_string_lossy()
                .replace(r"\\?\", "");
            format!(
                "{}\\{}",
                canon_parent,
                pdf_path.file_name().unwrap_or_default().to_string_lossy()
            )
        } else {
            pdf_path.to_string_lossy().to_string()
        };

        const PS_WORD_TO_PDF: &str = "$ErrorActionPreference='Stop'; \
             $word = New-Object -ComObject Word.Application; \
             $word.Visible = $false; \
             $word.DisplayAlerts = 0; \
             try { \
               $doc = $word.Documents.Open($env:EC_CRM_WORD_DOCX_PATH, $false, $true); \
               $doc.ExportAsFixedFormat($env:EC_CRM_WORD_PDF_PATH, 17); \
               $doc.Close($false); \
             } finally { \
               $word.Quit(); \
             }";

        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", PS_WORD_TO_PDF])
            .env("EC_CRM_WORD_DOCX_PATH", &abs_docx)
            .env("EC_CRM_WORD_PDF_PATH", &abs_pdf);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        if let Ok(status) = cmd.status() {
            if status.success() && pdf_path.exists() {
                return true;
            }
        }
        false
    }

    fn pdf_escape_latin(s: &str) -> String {
        s.replace('\\', "\\\\")
            .replace('(', "\\(")
            .replace(')', "\\)")
    }

    fn utf16be_hex(s: &str) -> String {
        let mut out = String::with_capacity(s.len() * 4);
        for unit in s.encode_utf16() {
            use std::fmt::Write;
            let _ = write!(&mut out, "{:04X}", unit);
        }
        out
    }

    fn emit_mixed_text(
        stream: &mut String,
        x: f32,
        y: f32,
        text: &str,
        latin_font: &str,
        size: f32,
    ) {
        use std::fmt::Write;
        let _ = writeln!(stream, "BT 1 0 0 1 {:.2} {:.2} Tm", x, y);
        let mut ascii_buf = String::new();
        let mut cjk_buf = String::new();

        for ch in text.chars() {
            if (' '..='~').contains(&ch) {
                if !cjk_buf.is_empty() {
                    let _ = writeln!(stream, "/F2 {:.1} Tf <{}> Tj", size, Self::utf16be_hex(&cjk_buf));
                    cjk_buf.clear();
                }
                ascii_buf.push(ch);
            } else if ch >= ' ' {
                if !ascii_buf.is_empty() {
                    let _ = writeln!(
                        stream,
                        "/{} {:.1} Tf ({}) Tj",
                        latin_font,
                        size,
                        Self::pdf_escape_latin(&ascii_buf)
                    );
                    ascii_buf.clear();
                }
                cjk_buf.push(ch);
            }
        }
        if !ascii_buf.is_empty() {
            let _ = writeln!(
                stream,
                "/{} {:.1} Tf ({}) Tj",
                latin_font,
                size,
                Self::pdf_escape_latin(&ascii_buf)
            );
        }
        if !cjk_buf.is_empty() {
            let _ = writeln!(stream, "/F2 {:.1} Tf <{}> Tj", size, Self::utf16be_hex(&cjk_buf));
        }
        stream.push_str("ET\n");
    }

    fn estimate_mixed_width(text: &str, size: f32) -> f32 {
        text.chars()
            .map(|c| if (' '..='~').contains(&c) { 0.52 * size } else { size })
            .sum()
    }

    fn emit_mixed_text_right(
        stream: &mut String,
        right_x: f32,
        y: f32,
        text: &str,
        latin_font: &str,
        size: f32,
    ) {
        let w = Self::estimate_mixed_width(text, size);
        let start_x = (right_x - w).max(45.0);
        Self::emit_mixed_text(stream, start_x, y, text, latin_font, size);
    }

    fn wrap_mixed_text(text: &str, max_width_pts: f32, size: f32) -> Vec<String> {
        let mut lines = Vec::new();
        for raw_line in text.lines() {
            let trimmed = raw_line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let mut current = String::new();
            let mut cur_w = 0.0_f32;
            for ch in trimmed.chars() {
                let cw = if (' '..='~').contains(&ch) {
                    0.52 * size
                } else {
                    size
                };
                if !current.is_empty() && cur_w + cw > max_width_pts {
                    if let Some(last_space) = current.rfind(' ') {
                        let tail = current[last_space + 1..].to_string();
                        if !tail.is_empty() && tail.chars().all(|c| c.is_ascii()) {
                            let head = current[..last_space].trim_end().to_string();
                            if !head.is_empty() {
                                lines.push(head);
                                current = format!("{}{}", tail, ch);
                                cur_w = Self::estimate_mixed_width(&current, size);
                                continue;
                            }
                        }
                    }
                    lines.push(current);
                    current = ch.to_string();
                    cur_w = cw;
                } else {
                    current.push(ch);
                    cur_w += cw;
                }
            }
            if !current.is_empty() {
                lines.push(current);
            }
        }
        if lines.is_empty() {
            lines.push(String::new());
        }
        lines
    }

    pub fn write_builtin_pdf(
        pdf_path: &Path,
        company: &CompanyProfile,
        client: &Client,
        doc: &Document,
    ) -> CrmResult<()> {
        use std::fmt::Write;
        let mut stream = String::new();
        let mut y = 785.0_f32;

        let co_title = if !company.company_name_tc.trim().is_empty()
            && !company.company_name_en.trim().is_empty()
        {
            format!(
                "{}  {}",
                company.company_name_tc.trim(),
                company.company_name_en.trim()
            )
        } else if !company.company_name_en.trim().is_empty() {
            company.company_name_en.trim().to_string()
        } else {
            company.company_name_tc.trim().to_string()
        };
        Self::emit_mixed_text(&mut stream, 45.0, y, &co_title, "F1B", 13.0);
        Self::emit_mixed_text_right(
            &mut stream,
            550.0,
            y,
            &doc.doc_type.to_uppercase(),
            "F1B",
            14.0,
        );
        y -= 15.0;

        let co_contact = format!(
            "{}{}",
            company.email.trim(),
            if company.phone.trim().is_empty() {
                String::new()
            } else {
                format!("  |  {}", company.phone.trim())
            }
        );
        if !co_contact.trim().is_empty() {
            Self::emit_mixed_text(&mut stream, 45.0, y, co_contact.trim(), "F1", 8.5);
        }
        Self::emit_mixed_text_right(&mut stream, 550.0, y, &doc.doc_number, "F1B", 10.0);
        y -= 13.0;

        let co_addr = if !company.address_tc.trim().is_empty() {
            company.address_tc.trim()
        } else {
            company.address_en.trim()
        };
        if !co_addr.is_empty() {
            for line in Self::wrap_mixed_text(co_addr, 300.0, 8.5) {
                Self::emit_mixed_text(&mut stream, 45.0, y, &line, "F1", 8.5);
                y -= 11.0;
            }
        }

        y -= 4.0;
        let _ = writeln!(
            stream,
            "0.15 0.39 0.92 RG 1.5 w 45.00 {:.2} m 550.00 {:.2} l S 0 0 0 RG 0.5 w",
            y, y
        );
        y -= 16.0;

        Self::emit_mixed_text(
            &mut stream,
            45.0,
            y,
            &format!("BILL TO ({}):", client.customer_no.as_deref().unwrap_or("-")),
            "F1B",
            8.5,
        );
        Self::emit_mixed_text_right(
            &mut stream,
            550.0,
            y,
            &format!("Issue Date: {}", doc.issue_date),
            "F1",
            9.0,
        );
        y -= 13.0;

        for line in Self::wrap_mixed_text(&client.company_name, 310.0, 10.0) {
            Self::emit_mixed_text(&mut stream, 45.0, y, &line, "F1B", 10.0);
            y -= 13.0;
        }
        if let Some(due) = doc.due_date.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Self::emit_mixed_text_right(
                &mut stream,
                550.0,
                y + 13.0,
                &format!("Due Date: {}", due),
                "F1",
                9.0,
            );
        }
        if let Some(r) = doc.reference.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            for line in Self::wrap_mixed_text(&format!("Ref: {}", r), 480.0, 8.5) {
                Self::emit_mixed_text(&mut stream, 45.0, y, &line, "F1", 8.5);
                y -= 11.0;
            }
        }

        y -= 8.0;
        let _ = writeln!(
            stream,
            "0.95 0.96 0.98 rg 45.00 {:.2} 505.00 18.00 re f 0 0 0 rg",
            y - 5.0
        );
        Self::emit_mixed_text(&mut stream, 50.0, y, "#", "F1B", 8.5);
        Self::emit_mixed_text(&mut stream, 72.0, y, "DESCRIPTION", "F1B", 8.5);
        if !doc.hide_qty_price {
            Self::emit_mixed_text_right(&mut stream, 380.0, y, "QTY", "F1B", 8.5);
            Self::emit_mixed_text_right(&mut stream, 462.0, y, "UNIT PRICE", "F1B", 8.5);
        }
        Self::emit_mixed_text_right(
            &mut stream,
            545.0,
            y,
            &format!("AMOUNT ({})", doc.currency),
            "F1B",
            8.5,
        );
        y -= 10.0;
        let _ = writeln!(
            stream,
            "0.80 0.84 0.88 RG 45.00 {:.2} m 550.00 {:.2} l S 0 0 0 RG",
            y, y
        );
        y -= 14.0;

        for (i, item) in doc.items.iter().enumerate() {
            if y < 95.0 {
                break;
            }
            let desc_lines = Self::wrap_mixed_text(&item.description, 250.0, 9.0);
            Self::emit_mixed_text(&mut stream, 50.0, y, &format!("{}", i + 1), "F1", 9.0);
            if !doc.hide_qty_price {
                Self::emit_mixed_text_right(
                    &mut stream,
                    380.0,
                    y,
                    &Self::format_decimal_2dp(item.quantity),
                    "F1",
                    9.0,
                );
                Self::emit_mixed_text_right(
                    &mut stream,
                    462.0,
                    y,
                    &Self::format_decimal_2dp(item.unit_price),
                    "F1",
                    9.0,
                );
            }
            Self::emit_mixed_text_right(
                &mut stream,
                545.0,
                y,
                &Self::format_decimal_2dp(item.line_total),
                "F1B",
                9.0,
            );
            for line in &desc_lines {
                Self::emit_mixed_text(&mut stream, 72.0, y, line, "F1", 9.0);
                y -= 12.0;
            }
            y -= 4.0;
            let _ = writeln!(
                stream,
                "0.90 0.92 0.94 RG 45.00 {:.2} m 550.00 {:.2} l S 0 0 0 RG",
                y + 2.0,
                y + 2.0
            );
            y -= 10.0;
        }

        y -= 6.0;
        Self::emit_mixed_text_right(
            &mut stream,
            455.0,
            y,
            "Subtotal:",
            "F1",
            9.5,
        );
        Self::emit_mixed_text_right(
            &mut stream,
            545.0,
            y,
            &format!("{} {}", doc.currency, Self::format_decimal_2dp(doc.subtotal)),
            "F1",
            9.5,
        );
        y -= 14.0;

        if doc.discount_amount > Decimal::ZERO {
            Self::emit_mixed_text_right(&mut stream, 455.0, y, "Discount:", "F1", 9.5);
            Self::emit_mixed_text_right(
                &mut stream,
                545.0,
                y,
                &format!(
                    "{} -{}",
                    doc.currency,
                    Self::format_decimal_2dp(doc.discount_amount)
                ),
                "F1",
                9.5,
            );
            y -= 14.0;
        }

        let _ = writeln!(
            stream,
            "0.15 0.39 0.92 RG 1.2 w 350.00 {:.2} m 550.00 {:.2} l S 0 0 0 RG 0.5 w",
            y + 9.0,
            y + 9.0
        );
        Self::emit_mixed_text_right(&mut stream, 455.0, y - 4.0, "Grand Total:", "F1B", 10.5);
        Self::emit_mixed_text_right(
            &mut stream,
            545.0,
            y - 4.0,
            &format!("{} {}", doc.currency, Self::format_decimal_2dp(doc.total_amount)),
            "F1B",
            10.5,
        );

        let stream_bytes = stream.as_bytes();
        let mut objects: Vec<Vec<u8>> = Vec::new();
        // 1: Catalog
        objects.push(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_vec());
        // 2: Pages
        objects.push(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_vec());
        // 3: Page
        objects.push(
            b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 4 0 R /F1B 5 0 R /F2 6 0 R >> >> /Contents 9 0 R >>\nendobj\n"
                .to_vec(),
        );
        // 4: Helvetica
        objects.push(
            b"4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>\nendobj\n"
                .to_vec(),
        );
        // 5: Helvetica-Bold
        objects.push(
            b"5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>\nendobj\n"
                .to_vec(),
        );
        // 6: CJK Type0 Font
        objects.push(
            b"6 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /MHei-Medium /Encoding /UniCNS-UTF16-H /DescendantFonts [7 0 R] >>\nendobj\n"
                .to_vec(),
        );
        // 7: CIDFontType0
        objects.push(
            b"7 0 obj\n<< /Type /Font /Subtype /CIDFontType0 /BaseFont /MHei-Medium /CIDSystemInfo << /Registry (Adobe) /Ordering (CNS1) /Supplement 6 >> /FontDescriptor 8 0 R /DW 1000 >>\nendobj\n"
                .to_vec(),
        );
        // 8: FontDescriptor
        objects.push(
            b"8 0 obj\n<< /Type /FontDescriptor /FontName /MHei-Medium /Flags 4 /FontBBox [-100 -250 1100 950] /ItalicAngle 0 /Ascent 880 /Descent -120 /CapHeight 750 /StemV 80 >>\nendobj\n"
                .to_vec(),
        );
        // 9: Content Stream
        let mut content_obj = format!("9 0 obj\n<< /Length {} >>\nstream\n", stream_bytes.len()).into_bytes();
        content_obj.extend_from_slice(stream_bytes);
        content_obj.extend_from_slice(b"endstream\nendobj\n");
        objects.push(content_obj);

        let mut pdf = Vec::new();
        pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
        let mut offsets = Vec::with_capacity(objects.len());
        for obj in &objects {
            offsets.push(pdf.len());
            pdf.extend_from_slice(obj);
        }

        let xref_offset = pdf.len();
        pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
        for off in offsets {
            pdf.extend_from_slice(format!("{:010} 00000 n \n", off).as_bytes());
        }
        pdf.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
                objects.len() + 1,
                xref_offset
            )
            .as_bytes(),
        );

        std::fs::write(pdf_path, pdf)?;
        Ok(())
    }

    pub fn get_portable_setup_status(vault_root: impl AsRef<Path>) -> PortableLibreOfficeSetupStatus {
        let diag = Self::detect(vault_root.as_ref());
        let tier3_info = diag.tiers.iter().find(|t| t.id == "portable_libreoffice");
        let tier3_available = tier3_info.map(|t| t.available).unwrap_or(false);

        let (tools_dir, target_dir) = if let Some(exe_path) =
            tier3_info.filter(|t| t.available).and_then(|t| t.executable_path.as_ref())
        {
            if let Some(root) = Path::new(exe_path)
                .parent()
                .and_then(|p| p.parent())
                .and_then(|p| p.parent())
                .and_then(|p| p.parent())
            {
                let parent_tools = root
                    .parent()
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|| Self::preferred_portable_tools_dir(vault_root.as_ref()));
                (parent_tools, root.to_path_buf())
            } else {
                let td = Self::preferred_portable_tools_dir(vault_root.as_ref());
                let tgt = td.join("LibreOfficePortable");
                (td, tgt)
            }
        } else {
            let td = Self::preferred_portable_tools_dir(vault_root.as_ref());
            let _ = std::fs::create_dir_all(&td);
            let tgt = td.join("LibreOfficePortable");
            (td, tgt)
        };

        let guard = portable_lo_mutex()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let is_active = matches!(
            guard.state.as_str(),
            "downloading" | "extracting" | "installer_wizard"
        );
        let (state, progress_pct, error) = if tier3_available && !is_active {
            ("completed".to_string(), 100, None)
        } else {
            (guard.state.clone(), guard.progress_pct, guard.error.clone())
        };
        PortableLibreOfficeSetupStatus {
            state,
            progress_pct,
            downloaded_mb: guard.downloaded_mb,
            total_mb: guard.total_mb,
            error,
            tier3_available,
            tools_dir: Self::resolve_abs_path(&tools_dir),
            target_dir: Self::resolve_abs_path(&target_dir),
        }
    }

    pub fn sha256_bytes_hex(data: &[u8]) -> String {
        let mut h = Sha256Hasher::new();
        h.update(data);
        h.finalize_hex()
    }

    pub fn sha256_file_hex(path: &Path) -> std::io::Result<String> {
        let mut file = std::fs::File::open(path)?;
        let mut h = Sha256Hasher::new();
        let mut buf = [0u8; 65536];
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            h.update(&buf[..n]);
        }
        Ok(h.finalize_hex())
    }

    pub fn pinned_tdf_portable_info() -> (&'static str, &'static str, &'static str) {
        (
            PINNED_LO_PORTABLE_VERSION,
            PINNED_LO_PORTABLE_URL,
            PINNED_LO_PORTABLE_SHA256,
        )
    }

    fn set_portable_lo_state(
        state: &str,
        progress_pct: u8,
        downloaded_mb: Option<f64>,
        total_mb: Option<f64>,
        error: Option<String>,
    ) {
        let mut guard = portable_lo_mutex()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        guard.state = state.to_string();
        guard.progress_pct = progress_pct;
        if let Some(d) = downloaded_mb {
            guard.downloaded_mb = d;
        }
        if let Some(t) = total_mb {
            guard.total_mb = t;
        }
        guard.error = error;
    }

    pub fn start_portable_setup(vault_root: PathBuf) -> PortableLibreOfficeSetupStatus {
        let current = Self::get_portable_setup_status(&vault_root);
        if current.tier3_available
            || matches!(
                current.state.as_str(),
                "downloading" | "extracting" | "installer_wizard"
            )
        {
            return current;
        }

        Self::set_portable_lo_state("downloading", 1, Some(0.0), Some(213.0), None);
        let thread_vault = vault_root.clone();

        std::thread::spawn(move || {
            let vault_root = thread_vault;
            let (_ver, url, expected_sha256) = Self::pinned_tdf_portable_info();

            let mut head_cmd = Command::new("curl.exe");
            head_cmd.args(["-fsSLI", "--max-time", "15", url]);
            #[cfg(windows)]
            head_cmd.creation_flags(CREATE_NO_WINDOW);

            let mut total_bytes: u64 = 223_346_688;
            if let Ok(head_out) = head_cmd.output() {
                if head_out.status.success() {
                    let headers = String::from_utf8_lossy(&head_out.stdout);
                    for line in headers.lines() {
                        let lower = line.to_ascii_lowercase();
                        if let Some(val) = lower.strip_prefix("content-length:") {
                            if let Ok(n) = val.trim().parse::<u64>() {
                                if n > 50_000_000 {
                                    total_bytes = n;
                                }
                            }
                        }
                    }
                }
            }
            Self::set_portable_lo_state(
                "downloading",
                1,
                Some(0.0),
                Some(total_bytes as f64 / 1_048_576.0),
                None,
            );

            let _ = std::fs::remove_dir_all(vault_root.join("staging").join("LibreOfficePortable"));
            let tools_dir = Self::preferred_portable_tools_dir(&vault_root);
            let target_dir = tools_dir.join("LibreOfficePortable");
            let _ = std::fs::remove_dir_all(&target_dir);
            if let Err(e) = std::fs::create_dir_all(&tools_dir) {
                Self::set_portable_lo_state(
                    "failed",
                    0,
                    None,
                    None,
                    Some(format!("Failed to prepare local tools directory: {}", e)),
                );
                return;
            }

            if let Ok(entries) = std::fs::read_dir(&tools_dir) {
                for entry in entries.flatten() {
                    let fname = entry.file_name();
                    let name_str = fname.to_string_lossy();
                    if name_str.starts_with("lo_setup_") && name_str.ends_with(".paf.exe") {
                        let _ = std::fs::remove_file(entry.path());
                    }
                }
            }

            let paf_path = tools_dir.join(format!("lo_setup_{}.paf.exe", uuid::Uuid::new_v4().simple()));

            let mut dl_cmd = Command::new("curl.exe");
            dl_cmd
                .args(["-fL", "-sS", "-o"])
                .arg(&paf_path)
                .arg(url)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::piped());
            #[cfg(windows)]
            dl_cmd.creation_flags(CREATE_NO_WINDOW);

            let mut child = match dl_cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    Self::set_portable_lo_state(
                        "failed",
                        0,
                        None,
                        None,
                        Some(format!("Failed to launch curl.exe: {}", e)),
                    );
                    return;
                }
            };

            let dl_status = loop {
                match child.try_wait() {
                    Ok(Some(status)) => break Ok(status),
                    Ok(None) => {
                        let cur_bytes = std::fs::metadata(&paf_path).map(|m| m.len()).unwrap_or(0);
                        let mb = cur_bytes as f64 / 1_048_576.0;
                        let pct = ((cur_bytes as f64 / total_bytes.max(1) as f64) * 82.0)
                            .round()
                            .clamp(1.0, 83.0) as u8;
                        Self::set_portable_lo_state("downloading", pct, Some(mb), None, None);
                        std::thread::sleep(std::time::Duration::from_millis(400));
                    }
                    Err(e) => break Err(e.to_string()),
                }
            };

            let mut curl_err = String::new();
            if let Some(mut pipe) = child.stderr.take() {
                let _ = pipe.read_to_string(&mut curl_err);
            }
            let exit_ok = match &dl_status {
                Ok(s) => s.success(),
                Err(_) => false,
            };
            let final_size = std::fs::metadata(&paf_path).map(|m| m.len()).unwrap_or(0);
            if !exit_ok || final_size <= 50_000_000 {
                let _ = std::fs::remove_file(&paf_path);
                let detail = match &dl_status {
                    Ok(s) if !s.success() => format!(
                        "curl.exe exited with {}{}",
                        s.code().map(|c| c.to_string()).unwrap_or_else(|| "signal".to_string()),
                        if curl_err.trim().is_empty() {
                            String::new()
                        } else {
                            format!(": {}", curl_err.trim())
                        }
                    ),
                    Err(e) => format!("Failed waiting for curl.exe: {}", e),
                    _ => format!("Downloaded file too small ({} bytes).", final_size),
                };
                Self::set_portable_lo_state(
                    "failed",
                    0,
                    None,
                    None,
                    Some(format!(
                        "Download failed or incomplete ({}). Check internet connection and try again.",
                        detail
                    )),
                );
                return;
            }

            Self::set_portable_lo_state(
                "extracting",
                86,
                Some(final_size as f64 / 1_048_576.0),
                None,
                None,
            );
            let actual_sha256 = match Self::sha256_file_hex(&paf_path) {
                Ok(digest) => digest,
                Err(e) => {
                    let _ = std::fs::remove_file(&paf_path);
                    Self::set_portable_lo_state(
                        "failed",
                        0,
                        None,
                        None,
                        Some(format!("Failed to hash downloaded installer: {}", e)),
                    );
                    return;
                }
            };
            if !actual_sha256.eq_ignore_ascii_case(expected_sha256) {
                let _ = std::fs::remove_file(&paf_path);
                Self::set_portable_lo_state(
                    "failed",
                    0,
                    None,
                    None,
                    Some(format!(
                        "SHA-256 integrity verification failed for LibreOffice Portable installer (expected {}, got {}). Downloaded file was deleted.",
                        expected_sha256, actual_sha256
                    )),
                );
                return;
            }

            let target_dir = tools_dir.join("LibreOfficePortable");
            let seven_zip = [
                r"C:\Program Files\7-Zip\7z.exe",
                r"C:\Program Files (x86)\7-Zip\7z.exe",
            ]
            .into_iter()
            .find(|p| Path::new(p).exists());

            if let Some(sz_exe) = seven_zip {
                Self::set_portable_lo_state(
                    "extracting",
                    90,
                    Some(final_size as f64 / 1_048_576.0),
                    None,
                    None,
                );
                let abs_paf = Self::resolve_abs_path(&paf_path);
                let abs_target = Self::resolve_abs_path(&target_dir);
                let mut sz_cmd = Command::new(sz_exe);
                sz_cmd.args(["x", &abs_paf, &format!("-o{}", abs_target), "-y"]);
                #[cfg(windows)]
                sz_cmd.creation_flags(CREATE_NO_WINDOW);
                match sz_cmd.output() {
                    Ok(out) if !out.status.success() => {
                        let _ = std::fs::remove_file(&paf_path);
                        let stderr = String::from_utf8_lossy(&out.stderr);
                        Self::set_portable_lo_state(
                            "failed",
                            0,
                            None,
                            None,
                            Some(format!(
                                "7-Zip extraction failed (exit code {:?}): {}",
                                out.status.code(),
                                stderr.trim()
                            )),
                        );
                        return;
                    }
                    Err(e) => {
                        let _ = std::fs::remove_file(&paf_path);
                        Self::set_portable_lo_state(
                            "failed",
                            0,
                            None,
                            None,
                            Some(format!("Failed to run 7z.exe: {}", e)),
                        );
                        return;
                    }
                    _ => {}
                }
            } else {
                Self::set_portable_lo_state(
                    "installer_wizard",
                    90,
                    Some(final_size as f64 / 1_048_576.0),
                    None,
                    None,
                );
                let abs_tools = Self::resolve_abs_path(&tools_dir);
                let mut wiz_cmd = Command::new(&paf_path);
                #[cfg(windows)]
                wiz_cmd.raw_arg(format!(
                    "/DESTINATION=\"{}\\\"",
                    abs_tools.trim_end_matches(['\\', '/'])
                ));
                #[cfg(not(windows))]
                wiz_cmd.arg(format!(
                    "/DESTINATION={}/",
                    abs_tools.trim_end_matches(['\\', '/'])
                ));
                match wiz_cmd.output() {
                    Ok(out) if !out.status.success() => {
                        let _ = std::fs::remove_file(&paf_path);
                        Self::set_portable_lo_state(
                            "failed",
                            0,
                            None,
                            None,
                            Some(format!(
                                "Portable installer exited with code {:?}. Setup was cancelled or failed.",
                                out.status.code()
                            )),
                        );
                        return;
                    }
                    Err(e) => {
                        let _ = std::fs::remove_file(&paf_path);
                        Self::set_portable_lo_state(
                            "failed",
                            0,
                            None,
                            None,
                            Some(format!("Failed to launch portable installer: {}", e)),
                        );
                        return;
                    }
                    _ => {}
                }
            }

            let _ = std::fs::remove_file(&paf_path);

            let ready = Self::detect(&vault_root)
                .tiers
                .iter()
                .any(|t| t.id == "portable_libreoffice" && t.available);
            if ready {
                Self::set_portable_lo_state("completed", 100, None, None, None);
            } else {
                Self::set_portable_lo_state(
                    "failed",
                    0,
                    None,
                    None,
                    Some(
                        "Extraction did not finish (soffice.exe not found in tools/LibreOfficePortable)."
                            .to_string(),
                    ),
                );
            }
        });

        Self::get_portable_setup_status(&vault_root)
    }
}

struct Sha256Hasher {
    state: [u32; 8],
    total_len: u64,
    buffer: [u8; 64],
    buf_len: usize,
}

impl Sha256Hasher {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];

    fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
                0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
            ],
            total_len: 0,
            buffer: [0u8; 64],
            buf_len: 0,
        }
    }

    fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for (i, chunk) in block.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(Self::K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    fn update(&mut self, data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);
        let mut idx = 0;
        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            if data.len() < need {
                self.buffer[self.buf_len..self.buf_len + data.len()].copy_from_slice(data);
                self.buf_len += data.len();
                return;
            }
            self.buffer[self.buf_len..64].copy_from_slice(&data[..need]);
            let blk = self.buffer;
            Self::compress(&mut self.state, &blk);
            self.buf_len = 0;
            idx = need;
        }
        while idx + 64 <= data.len() {
            let mut blk = [0u8; 64];
            blk.copy_from_slice(&data[idx..idx + 64]);
            Self::compress(&mut self.state, &blk);
            idx += 64;
        }
        if idx < data.len() {
            let rem = data.len() - idx;
            self.buffer[..rem].copy_from_slice(&data[idx..]);
            self.buf_len = rem;
        }
    }

    fn finalize_hex(mut self) -> String {
        let bit_len = self.total_len.wrapping_mul(8);
        self.update(&[0x80]);
        if self.buf_len > 56 {
            let pad = 64 - self.buf_len;
            self.buffer[self.buf_len..64].fill(0);
            let blk = self.buffer;
            Self::compress(&mut self.state, &blk);
            self.buf_len = 0;
            let _ = pad;
        }
        self.buffer[self.buf_len..56].fill(0);
        self.buffer[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let blk = self.buffer;
        Self::compress(&mut self.state, &blk);
        let mut hex = String::with_capacity(64);
        for word in self.state {
            use std::fmt::Write;
            let _ = write!(hex, "{:08x}", word);
        }
        hex
    }
}
