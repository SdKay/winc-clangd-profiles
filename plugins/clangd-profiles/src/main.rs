//! Winc code plugin: switch the clangd compilation database between build profiles.
//!
//! Winc runs this process on the local machine; every file operation goes through `winc/run`,
//! which executes on the host of the open folder (local, SSH, WSL or container).

mod store;
mod view;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use winc_plugin::{Call, Cancel, Fault, Handler, Host, Messages, Reply, serve};

use store::{Global, Local, Profile, Scope, Store, put};

const PAGE: &str = "profiles";
const STATUS: &str = "profile";
const LOCAL_STORE: &str = ".winc/clangd-profiles.json";
/// Shared by every folder on the host that holds the folder.
pub const GLOBAL_STORE: &str = "~/.config/clangd-profiles/profiles.json";
pub const MANAGE: &str = "管理配置…";

const APPLY: &str = include_str!("scripts/apply.sh");
const FIND: &str = include_str!("scripts/find.sh");
const SAVE: &str = include_str!("scripts/save.sh");
const READ: &str = include_str!("scripts/read.sh");
const EXISTS: &str = include_str!("scripts/exists.sh");

const UNSUPPORTED: &str =
    "Clangd Profiles 需要项目所在主机提供 sh，不支持 Windows 本地目录。请通过 WSL 或 SSH 打开项目。";

const RUN_TIMEOUT: Duration = Duration::from_secs(40);
/// How long the pick list may stay open.
const PICK_TIMEOUT: Duration = Duration::from_secs(3600);

type Done<T = ()> = Result<T, String>;

#[derive(Default)]
struct State {
    workspace: Value,
    flags: Vec<String>,
    open: bool,
    inputs: HashMap<String, String>,
    found: Vec<String>,
    /// Whether the user was told that the folder is not supported.
    warned: bool,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    /// Serialises read-modify-write of the stores and `.clangd`.
    changing: Mutex<()>,
}

#[derive(Clone)]
struct App {
    host: Host,
    shared: Arc<Shared>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn parse<T: DeserializeOwned + Default>(text: &str, path: &str) -> Done<T> {
    if text.trim().is_empty() {
        return Ok(T::default());
    }
    serde_json::from_str(text).map_err(|_| format!("{path} 格式错误，请修复后重试"))
}

/// The YAML flow sequence for `CompileFlags.Remove`, empty without flags.
fn yaml_list(flags: &[String]) -> String {
    if flags.is_empty() {
        return String::new();
    }
    let quoted: Vec<String> = flags.iter().map(|flag| format!("'{}'", flag.replace('\'', "''"))).collect();
    format!("[{}]", quoted.join(", "))
}

/// A folder of the Windows machine itself has no `sh`. WSL and SSH folders name a remote.
fn unsupported(windows: bool, workspace: &Value) -> bool {
    windows && !workspace.is_null() && workspace["remote"].is_null()
}

fn definition(profile: &Option<Profile>) -> Option<(&str, &str)> {
    profile.as_ref().map(|p| (p.cache.as_str(), p.compile_commands.as_str()))
}

impl App {
    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.shared.state)
    }

    fn request(&self, method: &str, params: Value, timeout: Duration) -> Done<Value> {
        self.host.request(method, params, timeout, &Cancel::default()).map_err(|error| {
            let value = error.to_value(self.host.messages());
            format!("{method}: {}", value["message"].as_str().unwrap_or_default())
        })
    }

    fn notify(&self, message: &str, error: bool) {
        let mut params = json!({"message": message});
        if error {
            params["level"] = json!("error");
        }
        self.host.notify("winc/notify", params);
    }

    /// Runs a POSIX shell script in the open folder, on the machine that holds it.
    fn run(&self, script: &str, args: &[&str], stdin: Option<&str>) -> Done<String> {
        let workspace = self.state().workspace.clone();
        if workspace.is_null() {
            return Err("请先打开一个目录".to_owned());
        }
        if unsupported(cfg!(windows), &workspace) {
            return Err(UNSUPPORTED.to_owned());
        }
        // With stdin used for data the script has to travel as an argument.
        let mut argv = match stdin {
            None => vec!["sh", "-s", "--"],
            Some(_) => vec!["sh", "-c", script, "sh"],
        };
        argv.extend_from_slice(args);
        let params = json!({"argv": argv, "cwd": workspace, "stdin": stdin.unwrap_or(script), "timeout": 30});
        let reply = self
            .request("winc/run", params, RUN_TIMEOUT)
            .map_err(|error| format!("无法在项目所在主机执行 sh（{error}）"))?;
        if reply["timedOut"] == true || reply["code"] != 0 {
            let stderr = reply["stderr"].as_str().unwrap_or_default().trim();
            return Err(if stderr.is_empty() { "命令执行失败" } else { stderr }.to_owned());
        }
        Ok(reply["stdout"].as_str().unwrap_or_default().to_owned())
    }

    fn load(&self) -> Done<Store> {
        let text = self.run(READ, &[LOCAL_STORE, GLOBAL_STORE], None)?;
        let (local, global) = text.split_once('\u{1e}').unwrap_or((&text, ""));
        Ok(Store {
            local: parse::<Local>(local, LOCAL_STORE)?,
            global: parse::<Global>(global, GLOBAL_STORE)?,
        })
    }

    fn write_store(&self, path: &str, data: &impl Serialize) -> Done {
        let text = serde_json::to_string_pretty(data).map_err(|e| e.to_string())? + "\n";
        self.run(SAVE, &[path], Some(&text)).map(drop)
    }

    /// Names of the profiles whose compile_commands.json is not there.
    fn missing(&self, profiles: &[Profile]) -> Done<HashSet<String>> {
        if profiles.is_empty() {
            return Ok(HashSet::new());
        }
        let paths: Vec<&str> = profiles.iter().map(|p| p.compile_commands.as_str()).collect();
        let flags = self.run(EXISTS, &paths, None)?;
        Ok(profiles
            .iter()
            .zip(flags.split_whitespace())
            .filter(|(_, flag)| *flag == "0")
            .map(|(profile, _)| profile.name.clone())
            .collect())
    }

    fn show_status(&self, store: &Store) {
        let active = store.local.active.as_deref().unwrap_or("未选择");
        self.host.notify(
            "winc/setStatus",
            json!({"id": STATUS, "text": format!("clangd: {active}"), "tooltip": "点击切换构建配置"}),
        );
    }

    fn render(&self, store: &Store) -> Done {
        if !self.state().open {
            return Ok(());
        }
        let profiles: Vec<Profile> = store.merged().into_iter().map(|each| each.profile).collect();
        let absent = self.missing(&profiles)?;
        let (folder, found) = {
            let state = self.state();
            let place = match &state.workspace["remote"] {
                Value::Null => &state.workspace,
                remote => remote,
            };
            (place["path"].as_str().unwrap_or_default().to_owned(), state.found.clone())
        };
        let nodes = view::page(store, &folder, &absent, &found);
        self.host.notify("winc/render", json!({"page": PAGE, "nodes": nodes}));
        Ok(())
    }

    /// Points `.clangd` at the profile, or removes the managed block. True when the json is missing.
    fn apply(&self, profile: Option<&Profile>) -> Done<bool> {
        let Some(profile) = profile else {
            self.run(APPLY, &[], None)?;
            return Ok(false);
        };
        let remove = yaml_list(&self.state().flags);
        let args = [profile.cache.as_str(), profile.compile_commands.as_str(), remove.as_str()];
        Ok(self.run(APPLY, &args, None)?.trim() == "missing")
    }

    fn announce(&self, profile: Option<&Profile>, absent: bool) {
        // Plugins cannot restart a language server, so the user is told where to do it.
        let restart = "点状态栏的 clangd → 重新启动语言服务器";
        match profile {
            None => self.notify(&format!("当前配置已移除，请重新选择，然后{restart}"), false),
            Some(p) if absent => self.notify(
                &format!("已切换到 {}，但 {} 还不存在。构建后{restart}", p.name, p.compile_commands),
                true,
            ),
            Some(p) => self.notify(&format!("已切换到 {}，{restart}后生效", p.name), false),
        }
    }

    /// Applies an edit of the profiles, and follows it in `.clangd` when the active one is affected.
    fn change(&self, edit: impl FnOnce(&App, &mut Store) -> Done) -> Done {
        let (store, moved) = {
            let _changing = lock(&self.shared.changing);
            let mut store = self.load()?;
            let before = store.active();
            edit(self, &mut store)?;
            let after = store.active();
            let moved = match definition(&before) != definition(&after) {
                true => Some((self.apply(after.as_ref())?, after)),
                false => None,
            };
            if store.active().is_none() {
                store.local.active = None;
            }
            self.write_store(LOCAL_STORE, &store.local)?;
            (store, moved)
        };
        self.show_status(&store);
        self.render(&store)?;
        if let Some((absent, profile)) = moved {
            self.announce(profile.as_ref(), absent);
        }
        Ok(())
    }

    /// Switches to a profile; selecting the active one again re-applies it.
    fn activate(&self, name: &str) -> Done {
        let (store, profile, absent) = {
            let _changing = lock(&self.shared.changing);
            let mut store = self.load()?;
            let profile = store.find(name).ok_or_else(|| format!("没有配置 {name}"))?;
            let absent = self.apply(Some(&profile))?;
            store.local.active = Some(name.to_owned());
            self.write_store(LOCAL_STORE, &store.local)?;
            (store, profile, absent)
        };
        self.show_status(&store);
        self.render(&store)?;
        self.announce(Some(&profile), absent);
        Ok(())
    }

    fn fill(&self, name: &str, cache: &str, path: &str) {
        for (key, value) in [("name", name), ("cache", cache), ("json", path)] {
            self.state().inputs.insert(key.to_owned(), value.to_owned());
            self.host.notify("winc/setInput", json!({"page": PAGE, "id": key, "value": value}));
        }
    }

    fn add(&self, scope: Scope) -> Done {
        let input = |key: &str| self.state().inputs.get(key).map_or(String::new(), |v| v.trim().to_owned());
        let (name, cache, path) = (input("name"), input("cache"), input("json"));
        if name.is_empty() || path.is_empty() {
            return Err("名称和 compile_commands.json 路径不能为空".to_owned());
        }
        let cache = if cache.is_empty() { format!(".cache/{name}") } else { cache };
        let profile = Profile { name: name.clone(), cache, compile_commands: path };

        self.change(move |app, store| {
            let mut others: Vec<Profile> = store.merged().into_iter().map(|each| each.profile).collect();
            others.extend(store.profiles_mut(scope).iter().cloned());
            let cache = profile.cache.trim_end_matches('/');
            if let Some(other) =
                others.iter().find(|p| p.name != profile.name && p.cache.trim_end_matches('/') == cache)
            {
                return Err(format!("cache 目录已被配置 {} 使用", other.name));
            }
            put(store.profiles_mut(scope), profile.clone());
            if scope == Scope::Global {
                app.write_store(GLOBAL_STORE, &store.global)?;
                if !store.local.inherit {
                    app.notify("已保存到全局配置，勾选“继承全局配置”后本目录可用", false);
                }
            }
            // The first profile takes effect at once.
            if store.local.active.is_none() && store.find(&profile.name).is_some() {
                store.local.active = Some(profile.name.clone());
            }
            Ok(())
        })?;
        self.fill("", "", "");
        Ok(())
    }

    fn remove(&self, scope: Scope, name: &str) -> Done {
        self.change(|app, store| {
            store.profiles_mut(scope).retain(|p| p.name != name);
            match scope {
                Scope::Global => app.write_store(GLOBAL_STORE, &store.global),
                Scope::Local => Ok(()),
            }
        })?;
        let place = if scope == Scope::Global { "全局" } else { "本目录" };
        self.notify(&format!("已删除{place}配置 {name}，cache 目录和索引保留"), false);
        Ok(())
    }

    /// Moves a local profile to the global store and starts inheriting it.
    fn promote(&self, name: &str) -> Done {
        self.change(|app, store| {
            let profile = store.local.profiles.iter().find(|p| p.name == name).cloned();
            let profile = profile.ok_or_else(|| format!("本目录没有配置 {name}"))?;
            put(&mut store.global.profiles, profile);
            app.write_store(GLOBAL_STORE, &store.global)?;
            store.local.profiles.retain(|p| p.name != name);
            store.local.inherit = true;
            Ok(())
        })?;
        self.notify(&format!("{name} 已移到全局配置"), false);
        Ok(())
    }

    fn click(&self, node: &str) -> Done {
        let (kind, name) = node.split_once(':').unwrap_or((node, ""));
        match kind {
            "add" => self.add(if name == "global" { Scope::Global } else { Scope::Local }),
            "scan" => {
                let found: Vec<String> = self.run(FIND, &[], None)?.lines().map(str::to_owned).collect();
                if found.is_empty() {
                    self.notify("目录下 5 层内没有找到 compile_commands.json", false);
                }
                self.state().found = found;
                self.render(&self.load()?)
            }
            "found" => {
                self.state().inputs.insert("json".to_owned(), name.to_owned());
                self.host.notify("winc/setInput", json!({"page": PAGE, "id": "json", "value": name}));
                Ok(())
            }
            "use" => self.activate(name),
            "edit" => {
                if let Some(profile) = self.load()?.find(name) {
                    self.fill(name, &profile.cache, &profile.compile_commands);
                }
                Ok(())
            }
            "del" => self.remove(Scope::Local, name),
            "gdel" => self.remove(Scope::Global, name),
            "promote" => self.promote(name),
            _ => Ok(()),
        }
    }

    fn open_page(&self) {
        if self.request("winc/showPage", json!({"page": PAGE}), RUN_TIMEOUT).is_err() {
            self.notify("请点击状态栏图标或标签栏的“clangd 构建配置”按钮打开配置页", false);
        }
    }

    fn pick(&self) -> Done {
        let store = self.load()?;
        let merged = store.merged();
        if merged.is_empty() {
            self.open_page();
            return Ok(());
        }
        let profiles: Vec<Profile> = merged.iter().map(|each| each.profile.clone()).collect();
        let active = store.local.active.as_deref();
        let items = view::pick_items(&merged, active, &self.missing(&profiles)?);
        let mut params = json!({"title": "选择构建配置（! 表示缺少 compile_commands.json）", "items": items});
        if let Some(at) = profiles.iter().position(|p| active == Some(&p.name)) {
            params["selected"] = json!(at);
        }
        let reply = self.request("winc/showPick", params, PICK_TIMEOUT)?;
        match reply["index"].as_u64().map(|at| at as usize) {
            None => Ok(()),
            Some(at) if at >= profiles.len() => {
                self.open_page();
                Ok(())
            }
            Some(at) => self.activate(&profiles[at].name),
        }
    }

    fn unsupported(&self) -> bool {
        unsupported(cfg!(windows), &self.state().workspace)
    }

    /// Draws the profile page, or says why there is none.
    fn show_page(&self) -> Done {
        if !self.unsupported() {
            return self.render(&self.load()?);
        }
        let nodes = [
            json!({"type": "heading", "text": "clangd 构建配置"}),
            json!({"type": "text", "text": UNSUPPORTED}),
        ];
        self.host.notify("winc/render", json!({"page": PAGE, "nodes": nodes}));
        Ok(())
    }

    fn refresh(&self) -> Done {
        let unsupported = self.unsupported();
        if unsupported || self.state().workspace.is_null() {
            self.host.notify("winc/setStatus", json!({"id": STATUS, "text": null}));
            if unsupported && !std::mem::replace(&mut self.state().warned, true) {
                self.notify(UNSUPPORTED, false);
            }
            if self.state().open && unsupported {
                self.show_page()?;
            }
            return Ok(());
        }
        let store = self.load()?;
        self.show_status(&store);
        self.render(&store)
    }

    /// Writes `.clangd` again after the flags to remove changed.
    fn reapply(&self) -> Done {
        let _changing = lock(&self.shared.changing);
        if let Some(profile) = self.load()?.active() {
            self.apply(Some(&profile))?;
        }
        Ok(())
    }

    /// Takes the setting from `winc/initialize` or `winc/settingsChanged`. True when it changed.
    fn read_flags(&self, params: &Value) -> bool {
        let text = params["settings"]["removeFlags"].as_str().unwrap_or_default();
        let flags: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
        let mut state = self.state();
        let changed = flags != state.flags;
        state.flags = flags;
        changed
    }

    fn background(&self, task: impl FnOnce(&App) -> Done + Send + 'static) {
        let app = self.clone();
        thread::spawn(move || {
            if let Err(message) = task(&app) {
                app.notify(&message, true);
            }
        });
    }

    fn receive(&self, method: &str, params: Value) {
        let text = |key: &str| params[key].as_str().unwrap_or_default().to_owned();
        match method {
            "winc/initialize" => {
                self.state().workspace = params["workspace"].clone();
                self.read_flags(&params);
                self.background(App::refresh);
            }
            "winc/settingsChanged" => {
                if self.read_flags(&params) && !self.state().workspace.is_null() && !self.unsupported() {
                    self.background(App::reapply);
                }
            }
            "winc/workspaceChanged" => {
                let open = !params["path"].is_null() || !params["remote"].is_null();
                {
                    let mut state = self.state();
                    state.workspace = if open { params.clone() } else { Value::Null };
                    state.found.clear();
                }
                self.background(App::refresh);
            }
            "winc/connectionChanged" if params["state"] == "connected" => self.background(App::refresh),
            "winc/statusClicked" => self.background(App::pick),
            "winc/pageOpened" => {
                self.state().open = true;
                self.background(App::show_page);
            }
            "winc/pageClosed" => {
                let mut state = self.state();
                state.open = false;
                state.inputs.clear();
            }
            "winc/input" => {
                let (id, value) = (text("id"), text("value"));
                self.state().inputs.insert(id, value);
            }
            "winc/change" if params["id"] == "inherit" => {
                let inherit = params["value"] == true;
                self.background(move |app| {
                    app.change(|_, store| {
                        store.local.inherit = inherit;
                        Ok(())
                    })
                });
            }
            "winc/click" => {
                let id = text("id");
                self.background(move |app| app.click(&id));
            }
            _ => {}
        }
    }
}

struct Plugin(Arc<Shared>);

impl Handler for Plugin {
    fn notify(&self, host: &Host, method: &str, params: Value) {
        App { host: host.clone(), shared: self.0.clone() }.receive(method, params);
    }

    fn request(&self, _host: &Host, _call: &mut Call) -> Reply {
        Err(Fault::Method.into())
    }
}

fn main() {
    let words = r#"{"failed": "请求失败"}"#;
    let messages = Messages::new(&[("zh-CN", words)], |_| "failed");
    serve(messages, Plugin(Arc::default()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_local_windows_folders_are_unsupported() {
        let local = json!({"path": "C:\\src", "remote": null});
        let remote = json!({"path": null, "remote": {"host": "wsl=Ubuntu", "path": "/src"}});
        assert!(unsupported(true, &local));
        assert!(!unsupported(true, &remote));
        assert!(!unsupported(false, &local));
        assert!(!unsupported(true, &Value::Null));
    }

    #[test]
    fn flags_are_quoted_for_yaml() {
        assert_eq!(yaml_list(&[]), "");
        assert_eq!(yaml_list(&["--specs=*".into(), "a'b".into()]), "['--specs=*', 'a''b']");
    }

    #[test]
    fn scripts_have_unix_line_endings() {
        for script in [APPLY, FIND, SAVE, READ, EXISTS] {
            assert!(!script.contains('\r'));
        }
    }
}
