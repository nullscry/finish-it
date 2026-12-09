use std::{
    fs, io,
    path::{Path, PathBuf},
};

use rusqlite::{Connection, Result};

use crate::{Item, Topic};

/// Where finish-it keeps its database: the user's data directory, e.g.
/// `~/.local/share/finish-it/fit.db` on Linux.
pub fn default_db_path() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("finish-it")
        .join("fit.db")
}

/// Versions before 0.2 kept the database at `var/fit.db` relative to the
/// directory finish-it was started from. If that file exists and the new one
/// doesn't, copy it over so existing progress isn't lost.
pub fn migrate_legacy_db(legacy: &Path, new: &Path) -> io::Result<bool> {
    if new.exists() || !legacy.is_file() {
        return Ok(false);
    }
    if let Some(parent) = new.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(legacy, new)?;
    Ok(true)
}

/// Open the database at `path`, creating it (and its directory) if needed.
pub fn open_db(path: &Path) -> Result<Connection, Box<dyn std::error::Error>> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    init_schema(&conn)?;
    Ok(conn)
}

pub fn init_schema(conn: &Connection) -> Result<()> {
    // SQLite ignores foreign keys (and so ON DELETE CASCADE) unless this is
    // turned on for every connection.
    conn.pragma_update(None, "foreign_keys", true)?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS topics(
            name VARCHAR(256) NOT NULL,
            created TIMESTAMP DEFAULT CURRENT_TIMESTAMP NOT NULL,
            PRIMARY KEY(name)
        );
        CREATE TABLE IF NOT EXISTS items(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name VARCHAR(256) NOT NULL,
            topicname VARCHAR(256) NOT NULL,
            isrecurring INTEGER DEFAULT 0 NOT NULL,
            percentage INTEGER DEFAULT 0 NOT NULL,
            timesfinished INTEGER DEFAULT 0 NOT NULL,
            daylimit INTEGER DEFAULT 0 NOT NULL,
            created TIMESTAMP DEFAULT CURRENT_TIMESTAMP NOT NULL,
            FOREIGN KEY(topicname) REFERENCES topics(name)
                ON DELETE CASCADE
                ON UPDATE CASCADE
        );
        -- Clean up items orphaned by older versions, which deleted topics
        -- without foreign keys enabled.
        DELETE FROM items WHERE topicname NOT IN (SELECT name FROM topics);",
    )
}

/// A new item as entered in the Add tab.
#[derive(Debug, Clone, PartialEq)]
pub struct NewItem {
    pub topic: String,
    pub name: String,
    pub isrecurring: bool,
    pub percentage: u8,
    pub timesfinished: u32,
    pub daylimit: u32,
}

pub fn read_topics_from_db(conn: &Connection) -> Result<Vec<Topic>> {
    let mut stmt = conn.prepare("SELECT name FROM topics ORDER BY created, name")?;
    let topics = stmt.query_map([], |row| Ok(Topic { name: row.get(0)? }))?;
    topics.collect()
}

pub fn read_items_count_from_db(conn: &Connection, topic: &str) -> Result<usize> {
    conn.query_row(
        "SELECT COUNT(*) FROM items WHERE topicname = ?1",
        [topic],
        |row| row.get::<_, i64>(0),
    )
    .map(|count| count as usize)
}

pub fn read_items_from_db(conn: &Connection, topic: &str) -> Result<Vec<Item>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, topicname, isrecurring, percentage, timesfinished, daylimit, created
         FROM items WHERE topicname = ?1 ORDER BY id",
    )?;
    let items = stmt.query_map([topic], |row| {
        Ok(Item {
            id: row.get(0)?,
            name: row.get(1)?,
            topicname: row.get(2)?,
            isrecurring: row.get(3)?,
            percentage: row.get(4)?,
            timesfinished: row.get(5)?,
            daylimit: row.get(6)?,
            created: row.get(7)?,
        })
    })?;
    items.collect()
}

pub fn insert_item(conn: &Connection, item: &NewItem) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO topics (name) VALUES (?1)",
        [&item.topic],
    )?;
    conn.execute(
        "INSERT INTO items (name, topicname, isrecurring, percentage, timesfinished, daylimit)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        (
            &item.name,
            &item.topic,
            item.isrecurring,
            item.percentage,
            item.timesfinished,
            item.daylimit,
        ),
    )?;
    Ok(())
}

pub fn update_item(conn: &Connection, item: &Item) -> Result<()> {
    conn.execute(
        "UPDATE items SET percentage = ?2, timesfinished = ?3 WHERE id = ?1",
        (item.id, item.percentage, item.timesfinished),
    )?;
    Ok(())
}

pub fn delete_item(conn: &Connection, item: &Item) -> Result<()> {
    conn.execute("DELETE FROM items WHERE id = ?1", [item.id])?;
    Ok(())
}

/// Delete a topic. Its items are removed with it by ON DELETE CASCADE.
pub fn delete_topic(conn: &Connection, topic: &Topic) -> Result<()> {
    conn.execute("DELETE FROM topics WHERE name = ?1", [&topic.name])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        init_schema(&conn).unwrap();
        conn
    }

    fn new_item(topic: &str, name: &str) -> NewItem {
        NewItem {
            topic: topic.to_string(),
            name: name.to_string(),
            isrecurring: false,
            percentage: 40,
            timesfinished: 0,
            daylimit: 7,
        }
    }

    fn topic(name: &str) -> Topic {
        Topic {
            name: name.to_string(),
        }
    }

    #[test]
    fn insert_and_read_back() {
        let conn = memory_db();
        insert_item(&conn, &new_item("Books", "Dune")).unwrap();
        insert_item(&conn, &new_item("Books", "Hyperion")).unwrap();

        let topics = read_topics_from_db(&conn).unwrap();
        assert_eq!(topics.len(), 1);
        assert_eq!(topics[0].name, "Books");

        let items = read_items_from_db(&conn, "Books").unwrap();
        let names: Vec<_> = items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["Dune", "Hyperion"]);
        assert_eq!(items[0].percentage, 40);
        assert_eq!(items[0].daylimit, 7);
        assert_eq!(read_items_count_from_db(&conn, "Books").unwrap(), 2);
    }

    #[test]
    fn names_with_quotes_are_handled() {
        // Regression: topic names used to be pasted into the SQL string, so
        // a name containing a double quote broke the query.
        let conn = memory_db();
        for name in [r#"Say "hi""#, "Bob's list", "\"; DROP TABLE items; --"] {
            insert_item(&conn, &new_item(name, "thing")).unwrap();
            assert_eq!(read_items_count_from_db(&conn, name).unwrap(), 1);
            assert_eq!(read_items_from_db(&conn, name).unwrap()[0].topicname, name);
        }
        assert_eq!(read_topics_from_db(&conn).unwrap().len(), 3);
    }

    #[test]
    fn deleting_a_topic_deletes_its_items() {
        // Regression: foreign keys were never enabled, so ON DELETE CASCADE
        // did nothing and items were orphaned.
        let conn = memory_db();
        insert_item(&conn, &new_item("Books", "Dune")).unwrap();
        insert_item(&conn, &new_item("Games", "Outer Wilds")).unwrap();

        delete_topic(&conn, &topic("Books")).unwrap();

        let total: i64 = conn
            .query_row("SELECT COUNT(*) FROM items", [], |r| r.get(0))
            .unwrap();
        assert_eq!(total, 1);
        assert_eq!(read_items_count_from_db(&conn, "Games").unwrap(), 1);
    }

    #[test]
    fn update_and_delete_item() {
        let conn = memory_db();
        insert_item(&conn, &new_item("Books", "Dune")).unwrap();
        let mut item = read_items_from_db(&conn, "Books").unwrap().remove(0);

        item.percentage = 100;
        item.timesfinished = 1;
        update_item(&conn, &item).unwrap();
        let reread = read_items_from_db(&conn, "Books").unwrap().remove(0);
        assert_eq!((reread.percentage, reread.timesfinished), (100, 1));

        delete_item(&conn, &item).unwrap();
        assert_eq!(read_items_count_from_db(&conn, "Books").unwrap(), 0);
    }

    #[test]
    fn open_db_creates_missing_directories() {
        // Regression: the database lived at a relative path whose directory
        // was never created, so a fresh install failed on first run.
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("a/b/fit.db");
        let conn = open_db(&path).unwrap();
        insert_item(&conn, &new_item("Books", "Dune")).unwrap();
        assert!(path.is_file());
    }

    #[test]
    fn legacy_db_is_copied_once() {
        let tmp = tempfile::TempDir::new().unwrap();
        let legacy = tmp.path().join("var/fit.db");
        let new = tmp.path().join("data/finish-it/fit.db");
        {
            let conn = open_db(&legacy).unwrap();
            insert_item(&conn, &new_item("Books", "Dune")).unwrap();
        }

        assert!(migrate_legacy_db(&legacy, &new).unwrap());
        assert!(!migrate_legacy_db(&legacy, &new).unwrap()); // never overwrites
        let conn = open_db(&new).unwrap();
        assert_eq!(read_items_count_from_db(&conn, "Books").unwrap(), 1);
    }

    #[test]
    fn opening_cleans_up_orphaned_items() {
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("fit.db");
        {
            // Simulate a database written by an older version.
            let conn = open_db(&path).unwrap();
            insert_item(&conn, &new_item("Books", "Dune")).unwrap();
            conn.pragma_update(None, "foreign_keys", false).unwrap();
            conn.execute("DELETE FROM topics", []).unwrap();
        }
        let conn = open_db(&path).unwrap();
        let total: i64 = conn
            .query_row("SELECT COUNT(*) FROM items", [], |r| r.get(0))
            .unwrap();
        assert_eq!(total, 0);
    }
}
