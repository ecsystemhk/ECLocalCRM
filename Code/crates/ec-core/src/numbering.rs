use crate::error::{CrmError, CrmResult};
use chrono::{Datelike, NaiveDate};
use regex::Regex;
use sqlx::SqlitePool;

pub struct NumberingPatternEngine;

impl NumberingPatternEngine {
    /// Computes the period key for sequence tracking based on policy (`Yearly`, `Monthly`, `Never`).
    pub fn period_key_for_date(reset_policy: &str, date: NaiveDate) -> String {
        match reset_policy.trim().to_ascii_lowercase().as_str() {
            "monthly" => format!("{:04}-{:02}", date.year(), date.month()),
            "never" | "continuous" => "CONTINUOUS".to_string(),
            _ => format!("{:04}", date.year()),
        }
    }

    /// Formats a pattern string (`INV#YYYY-XXXX`, `Q#YYYY-XXXXX`, `REC#YY-MM-XXXX`) for a given date and sequence number.
    pub fn format_pattern(pattern: &str, date: NaiveDate, sequence: i64) -> CrmResult<String> {
        if pattern.trim().is_empty() {
            return Err(CrmError::Validation("Numbering pattern cannot be empty".into()));
        }

        let year_full = format!("{:04}", date.year());
        let year_short = format!("{:02}", date.year() % 100);
        let month = format!("{:02}", date.month());
        let day = format!("{:02}", date.day());

        let mut rendered = pattern.replace("YYYY", &year_full);
        rendered = rendered.replace("YY", &year_short);
        rendered = rendered.replace("MM", &month);
        rendered = rendered.replace("DD", &day);

        let re = Regex::new(r"X+").unwrap();
        if let Some(mat) = re.find(&rendered) {
            let width = mat.as_str().len();
            let seq_str = format!("{:0width$}", sequence, width = width);
            let result = re.replacen(&rendered, 1, seq_str.as_str()).to_string();
            Ok(result)
        } else {
            Ok(format!("{}-{}", rendered, sequence))
        }
    }

    /// Non-mutating preview of the next document number.
    pub async fn preview_next(
        pool: &SqlitePool,
        doc_type: &str,
        pattern: &str,
        reset_policy: &str,
        date: NaiveDate,
    ) -> CrmResult<String> {
        let period_key = Self::period_key_for_date(reset_policy, date);
        let row: Option<(i64,)> = sqlx::query_as(
            "SELECT last_seq FROM document_sequences WHERE doc_type = ? AND period_key = ?",
        )
        .bind(doc_type)
        .bind(&period_key)
        .fetch_optional(pool)
        .await?;

        let stored_seq = row.map(|r| r.0).unwrap_or(0);
        let max_doc_seq = Self::max_existing_doc_seq(pool, doc_type, date).await?;
        let next_seq = stored_seq.max(max_doc_seq) + 1;
        Self::format_pattern(pattern, date, next_seq)
    }

    /// Atomically increments and allocates the next document number in SQLite.
    pub async fn allocate_next(
        pool: &SqlitePool,
        doc_type: &str,
        pattern: &str,
        reset_policy: &str,
        date: NaiveDate,
    ) -> CrmResult<String> {
        let period_key = Self::period_key_for_date(reset_policy, date);
        let max_doc_seq = Self::max_existing_doc_seq(pool, doc_type, date).await?;
        let mut tx = pool.begin().await?;

        sqlx::query(
            r#"
            INSERT INTO document_sequences (doc_type, period_key, last_seq)
            VALUES (?, ?, ?)
            ON CONFLICT(doc_type, period_key) DO UPDATE SET last_seq = MAX(document_sequences.last_seq, ?) + 1
            "#,
        )
        .bind(doc_type)
        .bind(&period_key)
        .bind(max_doc_seq + 1)
        .bind(max_doc_seq)
        .execute(&mut *tx)
        .await?;

        let (seq,): (i64,) = sqlx::query_as(
            "SELECT last_seq FROM document_sequences WHERE doc_type = ? AND period_key = ?",
        )
        .bind(doc_type)
        .bind(&period_key)
        .fetch_one(&mut *tx)
        .await?;

        tx.commit().await?;
        Self::format_pattern(pattern, date, seq)
    }

    async fn max_existing_doc_seq(
        pool: &SqlitePool,
        doc_type: &str,
        date: NaiveDate,
    ) -> CrmResult<i64> {
        let year_str = format!("{:04}", date.year());
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT doc_number, base_number FROM documents WHERE doc_type = ?",
        )
        .bind(doc_type)
        .fetch_all(pool)
        .await?;
        let mut max_seq: i64 = 0;
        let prefix_hyphen = format!("{}-", year_str);
        let prefix_under = format!("{}_", year_str);
        for (doc_no, base_no) in rows {
            for candidate in [&doc_no, &base_no] {
                for pfx in [&prefix_hyphen, &prefix_under] {
                    if let Some(idx) = candidate.find(pfx.as_str()) {
                        let after = &candidate[idx + pfx.len()..];
                        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
                        if let Ok(val) = digits.parse::<i64>() {
                            if val > max_seq {
                                max_seq = val;
                            }
                        }
                    }
                }
            }
        }
        Ok(max_seq)
    }

    /// Splits a document number into `(base_number, variant_tag)` for revision lineage.
    /// Examples:
    /// - `"2019_002"` -> `("2019_002", "")`
    /// - `"2019_002a"` -> `("2019_002", "a")`
    /// - `"2019_002d-1"` -> `("2019_002", "d-1")`
    /// - `"Q#2026-00001b"` -> `("Q#2026-00001", "b")`
    pub fn split_base_and_variant(doc_number: &str) -> (String, String) {
        let re = Regex::new(r"^(.+?\d)([a-zA-Z](?:-\d+)?)$").unwrap();
        if let Some(caps) = re.captures(doc_number.trim()) {
            (caps[1].to_string(), caps[2].to_string())
        } else {
            (doc_number.trim().to_string(), String::new())
        }
    }

    /// Computes the next revision variant tag (`""` -> `"a"`, `"a"` -> `"b"`, `"z"` -> `"z-1"`).
    pub fn next_variant_tag(current_tag: &str) -> String {
        if current_tag.is_empty() {
            return "a".to_string();
        }
        if current_tag.len() == 1 {
            let ch = current_tag.chars().next().unwrap();
            if ch.is_ascii_lowercase() && ch < 'z' {
                return ((ch as u8 + 1) as char).to_string();
            }
        }
        if let Some((prefix, num_str)) = current_tag.split_once('-') {
            if let Ok(n) = num_str.parse::<u32>() {
                return format!("{}-{}", prefix, n + 1);
            }
        }
        format!("{}-1", current_tag)
    }
}
