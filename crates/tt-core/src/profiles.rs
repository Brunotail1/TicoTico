//! User profiles: each person gets their own collection (cards, progress,
//! statistics) while deck media is shared to save disk space.
//!
//! Layout inside the app data folder:
//! ```text
//! profiles.json
//! media/                 shared images and audio
//! perfis/<id>/collection.db
//! perfis/<id>/backups/
//! ```

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::store::{now_secs, Store};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Profile {
    pub id: String,
    pub name: String,
    /// Avatar color as a hex string.
    pub color: String,
    pub created: i64,
    /// Audio volume, 0.0 to 1.0.
    pub volume: f32,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct ProfilesFile {
    profiles: Vec<Profile>,
    last_used: Option<String>,
}

pub struct Profiles {
    base: PathBuf,
    data: ProfilesFile,
}

impl Profiles {
    pub fn load(base: impl AsRef<Path>) -> Result<Self> {
        let base = base.as_ref().to_path_buf();
        std::fs::create_dir_all(base.join("perfis"))?;
        std::fs::create_dir_all(base.join("media"))?;
        let file = base.join("profiles.json");
        let data = if file.exists() {
            serde_json::from_slice(&std::fs::read(&file)?)?
        } else {
            ProfilesFile::default()
        };
        let mut p = Profiles { base, data };
        p.migrate_single_collection()?;
        Ok(p)
    }

    /// Versions before profiles kept one collection in `colecao/`.
    fn migrate_single_collection(&mut self) -> Result<()> {
        let old = self.base.join("colecao");
        if !old.join("collection.db").exists() || !self.data.profiles.is_empty() {
            return Ok(());
        }
        let profile = self.create("Meu perfil", "#C2410C")?;
        let dir = self.dir(&profile.id);
        for f in ["collection.db", "collection.db-wal", "collection.db-shm"] {
            if old.join(f).exists() {
                std::fs::rename(old.join(f), dir.join(f))?;
            }
        }
        if old.join("media").exists() {
            for entry in std::fs::read_dir(old.join("media"))? {
                let entry = entry?;
                let dest = self.base.join("media").join(entry.file_name());
                if !dest.exists() {
                    std::fs::rename(entry.path(), dest)?;
                }
            }
        }
        if self.base.join("backups").exists() {
            let _ = std::fs::rename(self.base.join("backups"), dir.join("backups"));
        }
        let _ = std::fs::remove_dir_all(&old);
        Ok(())
    }

    fn save(&self) -> Result<()> {
        let tmp = self.base.join("profiles.json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&self.data)?)?;
        std::fs::rename(tmp, self.base.join("profiles.json"))?;
        Ok(())
    }

    pub fn list(&self) -> &[Profile] {
        &self.data.profiles
    }

    pub fn last_used(&self) -> Option<&str> {
        self.data.last_used.as_deref()
    }

    pub fn get(&self, id: &str) -> Result<&Profile> {
        self.data
            .profiles
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| Error::Other("perfil não encontrado".into()))
    }

    fn get_mut(&mut self, id: &str) -> Result<&mut Profile> {
        self.data
            .profiles
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or_else(|| Error::Other("perfil não encontrado".into()))
    }

    pub fn dir(&self, id: &str) -> PathBuf {
        self.base.join("perfis").join(id)
    }

    pub fn media_dir(&self) -> PathBuf {
        self.base.join("media")
    }

    pub fn backup_dir(&self, id: &str) -> PathBuf {
        self.dir(id).join("backups")
    }

    fn clean_name(name: &str) -> Result<String> {
        let n: String = name.trim().chars().take(30).collect();
        if n.is_empty() {
            return Err(Error::Other("Digite um nome para o perfil.".into()));
        }
        Ok(n)
    }

    pub fn create(&mut self, name: &str, color: &str) -> Result<Profile> {
        let name = Self::clean_name(name)?;
        if self.data.profiles.iter().any(|p| p.name.eq_ignore_ascii_case(&name)) {
            return Err(Error::Other(format!("Já existe um perfil chamado {name}.")));
        }
        let mut n = self.data.profiles.len() + 1;
        while self.dir(&format!("p{n}")).exists() {
            n += 1;
        }
        let profile = Profile {
            id: format!("p{n}"),
            name,
            color: color.to_string(),
            created: now_secs(),
            volume: 0.6,
        };
        std::fs::create_dir_all(self.dir(&profile.id))?;
        self.data.profiles.push(profile.clone());
        self.save()?;
        Ok(profile)
    }

    pub fn update(&mut self, id: &str, name: &str, color: &str) -> Result<Profile> {
        let name = Self::clean_name(name)?;
        if self.data.profiles.iter().any(|p| p.id != id && p.name.eq_ignore_ascii_case(&name)) {
            return Err(Error::Other(format!("Já existe um perfil chamado {name}.")));
        }
        let p = self.get_mut(id)?;
        p.name = name;
        p.color = color.to_string();
        let out = p.clone();
        self.save()?;
        Ok(out)
    }

    pub fn set_volume(&mut self, id: &str, volume: f32) -> Result<()> {
        self.get_mut(id)?.volume = volume.clamp(0.0, 1.0);
        self.save()
    }

    /// Deletes the profile and its cards, progress and statistics.
    pub fn delete(&mut self, id: &str) -> Result<()> {
        self.get(id)?;
        self.data.profiles.retain(|p| p.id != id);
        if self.data.last_used.as_deref() == Some(id) {
            self.data.last_used = None;
        }
        self.save()?;
        let _ = std::fs::remove_dir_all(self.dir(id));
        Ok(())
    }

    /// Opens the profile's collection and remembers it as the last used one.
    pub fn open(&mut self, id: &str) -> Result<Store> {
        self.get(id)?;
        let store = Store::open_with_media(self.dir(id), self.media_dir())?;
        self.data.last_used = Some(id.to_string());
        self.save()?;
        Ok(store)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_open_delete_and_migrate() {
        let dir = tempfile::tempdir().unwrap();
        // an old single collection gets turned into the first profile
        {
            let old = Store::open(dir.path().join("colecao")).unwrap();
            old.get_or_create_deck("Antigo", 1).unwrap();
            std::fs::write(dir.path().join("colecao/media/a.mp3"), b"x").unwrap();
        }
        let mut p = Profiles::load(dir.path()).unwrap();
        assert_eq!(p.list().len(), 1);
        let first = p.list()[0].clone();
        let s = p.open(&first.id).unwrap();
        assert!(s.deck_tree().is_ok());
        assert!(dir.path().join("media/a.mp3").exists());
        assert!(!dir.path().join("colecao").exists());
        drop(s);

        let ana = p.create("Ana", "#2563EB").unwrap();
        assert!(p.create("ana", "#000").is_err());
        let s = p.open(&ana.id).unwrap();
        assert_eq!(s.home_stats().unwrap().total_cards, 0);
        drop(s);
        p.set_volume(&ana.id, 0.3).unwrap();
        let reloaded = Profiles::load(dir.path()).unwrap();
        assert_eq!(reloaded.get(&ana.id).unwrap().volume, 0.3);
        assert_eq!(reloaded.last_used(), Some(ana.id.as_str()));
        p.delete(&ana.id).unwrap();
        assert_eq!(p.list().len(), 1);
        assert!(!dir.path().join("perfis").join(&ana.id).exists());
    }
}
