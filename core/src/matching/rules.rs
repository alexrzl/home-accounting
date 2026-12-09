//! matching_rules (FR-MAT-03/07): паттерн → категория/счёт/теги, типы
//! exact/fuzzy/regex, приоритет и обучение правилам из мастера «Новая позиция».

use crate::accounts;
use crate::categories;
use crate::config::Config;
use crate::matching::MatchError;
use crate::payees;
use regex::RegexBuilder;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::collections::HashMap;

pub const MATCH_TYPES: [&str; 3] = ["fuzzy", "regex", "exact"];
const MAX_PATTERN_CHARS: usize = 200;
const MAX_PRIORITY: i64 = 1000;

#[derive(Debug, Clone, Serialize)]
pub struct RuleRow {
    pub id: String,
    pub pattern: String,
    pub match_type: String,
    pub category_id: Option<String>,
    pub account_id: Option<String>,
    pub priority: i64,
    pub created_from: Option<String>,
    pub tag_ids: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewRule {
    pub pattern: String,
    #[serde(default = "default_match_type")]
    pub match_type: String,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub account_id: Option<String>,
    #[serde(default = "default_priority")]
    pub priority: i64,
    #[serde(default)]
    pub tag_ids: Vec<String>,
    #[serde(default)]
    pub created_from: Option<String>,
}

fn default_match_type() -> String {
    "fuzzy".to_string()
}

fn default_priority() -> i64 {
    10
}

#[derive(sqlx::FromRow)]
struct RuleDb {
    id: String,
    pattern: String,
    match_type: String,
    category_id: Option<String>,
    account_id: Option<String>,
    priority: i64,
    created_from: Option<String>,
}

impl RuleDb {
    fn into_row(self, tag_ids: Vec<String>) -> RuleRow {
        RuleRow {
            id: self.id,
            pattern: self.pattern,
            match_type: self.match_type,
            category_id: self.category_id,
            account_id: self.account_id,
            priority: self.priority,
            created_from: self.created_from,
            tag_ids,
        }
    }
}

async fn load_tags(pool: &SqlitePool) -> Result<HashMap<String, Vec<String>>, sqlx::Error> {
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT rule_id, tag_id FROM matching_rule_tags ORDER BY rule_id, tag_id")
            .fetch_all(pool)
            .await?;
    let mut map: HashMap<String, Vec<String>> = HashMap::new();
    for (rule_id, tag_id) in rows {
        map.entry(rule_id).or_default().push(tag_id);
    }
    Ok(map)
}

pub async fn list(pool: &SqlitePool) -> Result<Vec<RuleRow>, MatchError> {
    let rows: Vec<RuleDb> = sqlx::query_as(
        "SELECT id, pattern, match_type, category_id, account_id, priority, created_from FROM matching_rules ORDER BY priority DESC, rowid",
    )
    .fetch_all(pool)
    .await?;
    let mut tags = load_tags(pool).await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let tag_ids = tags.remove(&row.id).unwrap_or_default();
            row.into_row(tag_ids)
        })
        .collect())
}

pub async fn add(pool: &SqlitePool, input: &NewRule) -> Result<RuleRow, MatchError> {
    let pattern = input.pattern.trim();
    if pattern.is_empty() {
        return Err(MatchError::InvalidInput(
            "rule pattern is empty".to_string(),
        ));
    }
    if pattern.chars().count() > MAX_PATTERN_CHARS {
        return Err(MatchError::InvalidInput(format!(
            "rule pattern is longer than {MAX_PATTERN_CHARS} characters"
        )));
    }
    let match_type = input.match_type.trim().to_ascii_lowercase();
    if !MATCH_TYPES.contains(&match_type.as_str()) {
        return Err(MatchError::InvalidInput(format!(
            "unsupported rule match_type: {}",
            input.match_type
        )));
    }
    if match_type == "regex" {
        RegexBuilder::new(pattern)
            .case_insensitive(true)
            .build()
            .map_err(|error| MatchError::InvalidInput(format!("invalid rule regex: {error}")))?;
    }
    if !(0..=MAX_PRIORITY).contains(&input.priority) {
        return Err(MatchError::InvalidInput(format!(
            "rule priority must be 0..={MAX_PRIORITY}"
        )));
    }
    if let Some(category_id) = &input.category_id {
        categories::get(pool, category_id).await?;
    }
    if let Some(account_id) = &input.account_id {
        accounts::get(pool, account_id).await?;
    }
    for tag_id in &input.tag_ids {
        let found: Option<String> = sqlx::query_scalar("SELECT id FROM tags WHERE id = ?1")
            .bind(tag_id)
            .fetch_optional(pool)
            .await?;
        if found.is_none() {
            return Err(MatchError::InvalidInput(format!("unknown tag: {tag_id}")));
        }
    }

    let id = uuid::Uuid::new_v4().to_string();
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO matching_rules (id, pattern, match_type, category_id, account_id, priority, created_from) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )
    .bind(&id)
    .bind(pattern)
    .bind(&match_type)
    .bind(&input.category_id)
    .bind(&input.account_id)
    .bind(input.priority)
    .bind(&input.created_from)
    .execute(&mut *tx)
    .await?;
    for tag_id in &input.tag_ids {
        sqlx::query("INSERT OR IGNORE INTO matching_rule_tags (rule_id, tag_id) VALUES (?1, ?2)")
            .bind(&id)
            .bind(tag_id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    get(pool, &id).await
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<RuleRow, MatchError> {
    let row: Option<RuleDb> = sqlx::query_as(
        "SELECT id, pattern, match_type, category_id, account_id, priority, created_from FROM matching_rules WHERE id = ?1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    let row = row.ok_or_else(|| MatchError::InvalidInput(format!("unknown rule: {id}")))?;
    let tag_ids: Vec<String> = sqlx::query_scalar(
        "SELECT tag_id FROM matching_rule_tags WHERE rule_id = ?1 ORDER BY tag_id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    Ok(row.into_row(tag_ids))
}

pub async fn delete(pool: &SqlitePool, id: &str) -> Result<(), MatchError> {
    let mut tx = pool.begin().await?;
    let deleted = sqlx::query("DELETE FROM matching_rules WHERE id = ?1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if deleted.rows_affected() == 0 {
        return Err(MatchError::InvalidInput(format!("unknown rule: {id}")));
    }
    sqlx::query("DELETE FROM matching_rule_tags WHERE rule_id = ?1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// Первое правило по убыванию priority, чей паттерн совпал с нормализованным
/// текстом (продавец чека/позиция).
pub async fn matching_rule(
    pool: &SqlitePool,
    normalized_text: &str,
    prefs: &Config,
) -> Result<Option<RuleRow>, MatchError> {
    let rules = list(pool).await?;
    Ok(rules
        .into_iter()
        .find(|rule| matches(rule, normalized_text, prefs.matching.fuzzy_threshold)))
}

pub fn matches(rule: &RuleRow, text: &str, fuzzy_threshold: f64) -> bool {
    let text = payees::normalize_name(text);
    let pattern = payees::normalize_name(&rule.pattern);
    match rule.match_type.as_str() {
        "exact" => !pattern.is_empty() && text == pattern,
        "fuzzy" => !pattern.is_empty() && strsim::jaro_winkler(&text, &pattern) >= fuzzy_threshold,
        "regex" => RegexBuilder::new(&rule.pattern)
            .case_insensitive(true)
            .build()
            .map(|regex| regex.is_match(&text))
            .unwrap_or(false),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn setup() -> (tempfile::TempDir, SqlitePool, String) {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(dir.path()).await.unwrap();
        crate::accounts::ensure_household(&pool, "RUB")
            .await
            .unwrap();
        crate::accounts::add(&pool, "Наличные", "cash", "RUB", 0.0)
            .await
            .unwrap();
        let category = crate::categories::add(&pool, "Продукты", "expense", None, None)
            .await
            .unwrap();
        (dir, pool, category.id)
    }

    #[tokio::test]
    async fn add_list_delete_roundtrip_with_tags() {
        let (_dir, pool, category_id) = setup().await;
        let tag = crate::tags::add(&pool, "еда").await.unwrap();
        let rule = add(
            &pool,
            &NewRule {
                pattern: "ООО «Магнит»".to_string(),
                match_type: "fuzzy".to_string(),
                category_id: Some(category_id.clone()),
                account_id: None,
                priority: 20,
                tag_ids: vec![tag.id.clone()],
                created_from: Some("receipt-1".to_string()),
            },
        )
        .await
        .unwrap();
        assert_eq!(rule.tag_ids, vec![tag.id.clone()]);
        let all = list(&pool).await.unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].priority, 20);
        delete(&pool, &rule.id).await.unwrap();
        assert!(list(&pool).await.unwrap().is_empty());
        assert!(matches!(
            delete(&pool, &rule.id).await,
            Err(MatchError::InvalidInput(_))
        ));
        pool.close().await;
    }

    #[tokio::test]
    async fn rejects_invalid_regex_and_unknown_refs() {
        let (_dir, pool, _category_id) = setup().await;
        let invalid = add(
            &pool,
            &NewRule {
                pattern: "([".to_string(),
                match_type: "regex".to_string(),
                category_id: None,
                account_id: None,
                priority: 10,
                tag_ids: vec![],
                created_from: None,
            },
        )
        .await;
        assert!(matches!(invalid, Err(MatchError::InvalidInput(_))));
        let unknown_category = add(
            &pool,
            &NewRule {
                pattern: "магнит".to_string(),
                match_type: "exact".to_string(),
                category_id: Some("missing".to_string()),
                account_id: None,
                priority: 10,
                tag_ids: vec![],
                created_from: None,
            },
        )
        .await;
        assert!(matches!(
            unknown_category,
            Err(MatchError::Categories(_)) | Err(MatchError::InvalidInput(_))
        ));
        pool.close().await;
    }

    #[tokio::test]
    async fn tag_delete_unlinks_rule_tags() {
        let (_dir, pool, category_id) = setup().await;
        let tag = crate::tags::add(&pool, "еда").await.unwrap();
        let rule = add(
            &pool,
            &NewRule {
                pattern: "магнит".to_string(),
                match_type: "fuzzy".to_string(),
                category_id: Some(category_id),
                account_id: None,
                priority: 10,
                tag_ids: vec![tag.id.clone()],
                created_from: None,
            },
        )
        .await
        .unwrap();
        crate::tags::delete(&pool, &tag.id).await.unwrap();
        assert!(get(&pool, &rule.id).await.unwrap().tag_ids.is_empty());
        pool.close().await;
    }

    #[tokio::test]
    async fn matching_uses_priority_then_pattern_type() {
        let (_dir, pool, category_id) = setup().await;
        add(
            &pool,
            &NewRule {
                pattern: "магнит".to_string(),
                match_type: "fuzzy".to_string(),
                category_id: Some(category_id.clone()),
                account_id: None,
                priority: 5,
                tag_ids: vec![],
                created_from: None,
            },
        )
        .await
        .unwrap();
        let high = add(
            &pool,
            &NewRule {
                pattern: "магнит".to_string(),
                match_type: "exact".to_string(),
                category_id: Some(category_id.clone()),
                account_id: None,
                priority: 50,
                tag_ids: vec![],
                created_from: None,
            },
        )
        .await
        .unwrap();
        let prefs = Config::default();
        let found = matching_rule(&pool, &payees::normalize_name("ООО «Магнит»"), &prefs)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.id, high.id);
        pool.close().await;
    }

    #[tokio::test]
    async fn regex_matches_normalized_merchant() {
        let (_dir, pool, category_id) = setup().await;
        add(
            &pool,
            &NewRule {
                pattern: "^магнит".to_string(),
                match_type: "regex".to_string(),
                category_id: Some(category_id.clone()),
                account_id: None,
                priority: 10,
                tag_ids: vec![],
                created_from: None,
            },
        )
        .await
        .unwrap();
        let found = matching_rule(
            &pool,
            &payees::normalize_name("Магнит-2"),
            &Config::default(),
        )
        .await
        .unwrap();
        assert!(found.is_some());
        pool.close().await;
    }
}
