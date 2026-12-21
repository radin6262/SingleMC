use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub username: String,
    #[serde(default = "default_kind")]
    pub kind: String,
}

fn default_kind() -> String {
    "offline".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
struct AccountsFile {
    #[serde(default)]
    accounts: Vec<Account>,
    #[serde(default)]
    active: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Accounts {
    pub list: Vec<Account>,
    pub active: Option<String>,
}

impl Accounts {
    pub fn load(data_dir: &Path) -> Self {
        let file: AccountsFile = fs::read_to_string(data_dir.join("accounts.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let mut a = Accounts {
            list: file.accounts,
            active: file.active,
        };
        if a.active.is_none() || !a.list.iter().any(|x| Some(&x.id) == a.active.as_ref()) {
            a.active = a.list.first().map(|x| x.id.clone());
        }
        a
    }

    pub fn save(&self, data_dir: &Path) {
        let file = AccountsFile {
            accounts: self.list.clone(),
            active: self.active.clone(),
        };
        if let Ok(t) = serde_json::to_string_pretty(&file) {
            let _ = fs::write(data_dir.join("accounts.json"), t);
        }
    }

    pub fn active_account(&self) -> Option<&Account> {
        let id = self.active.as_ref()?;
        self.list.iter().find(|a| &a.id == id)
    }

    pub fn add_offline(&mut self, name: &str) -> Account {
        let id = format!(
            "{:x}{:x}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
            self.list.len()
        );
        let acc = Account {
            id,
            username: name.to_string(),
            kind: "offline".to_string(),
        };
        self.list.push(acc.clone());
        if self.active.is_none() {
            self.active = Some(acc.id.clone());
        }
        acc
    }

    pub fn find_by_name(&self, name: &str) -> Option<&Account> {
        self.list.iter().find(|a| a.username == name)
    }

    pub fn remove(&mut self, id: &str) {
        self.list.retain(|a| a.id != id);
        if self.active.as_deref() == Some(id) {
            self.active = self.list.first().map(|a| a.id.clone());
        }
    }
}

/// The offline UUID that Minecraft uses for a player name.
pub fn offline_uuid(name: &str) -> String {
    use md5::{Digest, Md5};
    let mut h = Md5::new();
    h.update(format!("OfflinePlayer:{name}").as_bytes());
    let d = h.finalize();
    let mut b = [0u8; 16];
    b.copy_from_slice(&d);
    b[6] = (b[6] & 0x0f) | 0x30;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

/// Check a player name. Offline names are 1 to 16 characters, no spaces.
pub fn valid_username(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("Enter a player name.".to_string());
    }
    if name.chars().count() > 16 {
        return Err("A player name can have at most 16 characters.".to_string());
    }
    if name.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("A player name cannot have spaces.".to_string());
    }
    Ok(())
}
