//! Profiles of the open folder and of the host, and how they combine.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub name: String,
    pub cache: String,
    pub compile_commands: String,
}

/// `.winc/clangd-profiles.json`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Local {
    #[serde(default)]
    pub inherit: bool,
    #[serde(default)]
    pub active: Option<String>,
    pub profiles: Vec<Profile>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Global {
    pub profiles: Vec<Profile>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Local,
    Global,
}

#[derive(Clone, Debug, Default)]
pub struct Store {
    pub local: Local,
    pub global: Global,
}

/// A profile as the folder sees it.
#[derive(Clone, Debug)]
pub struct Merged {
    pub profile: Profile,
    pub label: &'static str,
    pub local: bool,
}

impl Store {
    /// Global profiles first, a local one of the same name replacing it.
    pub fn merged(&self) -> Vec<Merged> {
        let mut merged: Vec<Merged> = Vec::new();
        if self.local.inherit {
            merged.extend(self.global.profiles.iter().map(|profile| Merged {
                profile: profile.clone(),
                label: "全局",
                local: false,
            }));
        }
        for profile in &self.local.profiles {
            let item = Merged { profile: profile.clone(), label: "本目录", local: true };
            match merged.iter_mut().find(|each| each.profile.name == profile.name) {
                Some(each) => *each = Merged { label: "本目录覆盖全局", ..item },
                None => merged.push(item),
            }
        }
        merged
    }

    pub fn find(&self, name: &str) -> Option<Profile> {
        self.merged().into_iter().map(|each| each.profile).find(|each| each.name == name)
    }

    pub fn active(&self) -> Option<Profile> {
        self.local.active.as_deref().and_then(|name| self.find(name))
    }

    pub fn profiles_mut(&mut self, scope: Scope) -> &mut Vec<Profile> {
        match scope {
            Scope::Local => &mut self.local.profiles,
            Scope::Global => &mut self.global.profiles,
        }
    }
}

/// Replaces the profile of the same name, or appends.
pub fn put(profiles: &mut Vec<Profile>, profile: Profile) {
    match profiles.iter_mut().find(|each| each.name == profile.name) {
        Some(each) => *each = profile,
        None => profiles.push(profile),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(name: &str, cache: &str) -> Profile {
        Profile { name: name.into(), cache: cache.into(), compile_commands: "json".into() }
    }

    #[test]
    fn a_local_profile_replaces_the_global_one_in_place() {
        let mut store = Store::default();
        store.global.profiles = vec![profile("a", "ga"), profile("b", "gb")];
        store.local.profiles = vec![profile("c", "lc"), profile("a", "la")];
        assert_eq!(store.merged().len(), 2);
        store.local.inherit = true;
        let seen: Vec<_> = store.merged().iter().map(|m| (m.profile.cache.clone(), m.label)).collect();
        assert_eq!(seen, [("la".into(), "本目录覆盖全局"), ("gb".into(), "全局"), ("lc".into(), "本目录")]);
    }

    #[test]
    fn put_replaces_by_name() {
        let mut profiles = vec![profile("a", "1")];
        put(&mut profiles, profile("a", "2"));
        put(&mut profiles, profile("b", "3"));
        assert_eq!(profiles, [profile("a", "2"), profile("b", "3")]);
    }
}
