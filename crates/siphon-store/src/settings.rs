use rusqlite::OptionalExtension;

use crate::db::{Database, StoreError};
use crate::models::Settings;

const SETTINGS_KEY: &str = "settings";

impl Database {
    pub fn get_settings(&self) -> Result<Settings, StoreError> {
        self.with_conn(|conn| {
            let raw: Option<String> = conn
                .query_row(
                    "SELECT value FROM settings WHERE key = ?1",
                    [SETTINGS_KEY],
                    |row| row.get(0),
                )
                .optional()?;
            match raw {
                Some(json) => serde_json::from_str::<Settings>(&json)
                    .map(Settings::normalized)
                    .map_err(|error| StoreError::Invalid(error.to_string())),
                None => Ok(Settings::default()),
            }
        })
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), StoreError> {
        let json = serde_json::to_string(settings)
            .map_err(|error| StoreError::Invalid(error.to_string()))?;
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                rusqlite::params![SETTINGS_KEY, json],
            )?;
            Ok(())
        })
    }
}
