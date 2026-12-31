//! The nodes of the profile page and the items of the pick list.

use std::collections::HashSet;

use serde_json::{Value, json};

use crate::store::{Merged, Store};
use crate::{GLOBAL_STORE, MANAGE};

fn card(item: &Merged, active: bool, absent: bool) -> Value {
    let profile = &item.profile;
    let name = &profile.name;
    let mut title = vec![
        json!({"text": if active { "● " } else { "○ " },
               "fg": if active { "ansi:green" } else { "ansi:brightBlack" }}),
        json!({"text": name, "bold": true}),
        json!({"text": format!("   {}", item.label), "dim": true}),
    ];
    if active {
        title.push(json!({"text": "   使用中", "fg": "ansi:green"}));
    }
    if absent {
        title.push(json!({"text": "   ! 缺少 compile_commands.json", "fg": "ansi:yellow"}));
    }
    let mut buttons = vec![
        json!({"type": "button", "id": format!("use:{name}"),
               "text": if active { "重新应用" } else { "使用" }, "primary": !active}),
        json!({"type": "button", "id": format!("edit:{name}"), "text": "编辑", "subtle": true}),
    ];
    if item.local {
        buttons.push(json!({"type": "button", "id": format!("promote:{name}"), "text": "移到全局", "subtle": true}));
        buttons.push(json!({"type": "button", "id": format!("del:{name}"), "text": "删除", "subtle": true,
                            "tooltip": "只删除配置项，cache 目录保留"}));
    } else {
        buttons.push(json!({"type": "button", "id": format!("gdel:{name}"), "text": "从全局删除", "subtle": true,
                            "tooltip": "影响所有继承全局配置的目录"}));
    }
    json!({"type": "box", "id": format!("card:{name}"), "style": "card", "gap": 6, "children": [
        {"type": "text", "spans": title},
        {"type": "text", "mono": true, "muted": true, "text": format!("cache  {}", profile.cache)},
        {"type": "text", "mono": true, "muted": true, "text": format!("json   {}", profile.compile_commands)},
        {"type": "box", "direction": "row", "gap": 8, "children": buttons},
    ]})
}

pub fn page(store: &Store, folder: &str, absent: &HashSet<String>, found: &[String]) -> Vec<Value> {
    let merged = store.merged();
    let mut nodes = vec![
        json!({"type": "heading", "text": "clangd 构建配置"}),
        json!({"type": "text", "muted": true, "text": folder}),
        json!({"type": "checkbox", "id": "inherit", "label": "继承全局配置", "value": store.local.inherit,
               "tooltip": format!("{GLOBAL_STORE}，同名时本目录配置优先")}),
        json!({"type": "text", "muted": true,
               "text": format!("全局配置共 {} 项；同名时本目录配置优先。", store.global.profiles.len())}),
        json!({"type": "separator"}),
    ];
    if merged.is_empty() {
        nodes.push(json!({"type": "text", "muted": true, "text": "还没有可用配置，在下面添加，或勾选继承全局配置。"}));
    }
    nodes.extend(merged.iter().map(|item| {
        let name = &item.profile.name;
        card(item, store.local.active.as_ref() == Some(name), absent.contains(name))
    }));

    let mut form = vec![
        json!({"type": "text", "spans": [{"text": "添加 / 修改配置", "bold": true},
                                          {"text": "   同一位置的同名配置会被覆盖", "dim": true}]}),
        json!({"type": "input", "id": "name", "label": "名称", "placeholder": "例如 release"}),
        json!({"type": "input", "id": "cache", "label": "cache 目录", "placeholder": "默认 .cache/<名称>"}),
        json!({"type": "input", "id": "json", "label": "json 路径",
               "placeholder": "build_xxx/build/compile_commands.json"}),
        json!({"type": "button", "id": "scan", "text": "扫描本目录的 compile_commands.json", "subtle": true}),
    ];
    form.extend(found.iter().map(
        |path| json!({"type": "button", "id": format!("found:{path}"), "text": path, "subtle": true}),
    ));
    form.push(json!({"type": "box", "direction": "row", "gap": 8, "children": [
        {"type": "button", "id": "add:local", "text": "保存到本目录", "primary": true},
        {"type": "button", "id": "add:global", "text": "保存到全局"},
    ]}));
    nodes.push(json!({"type": "box", "id": "form", "style": "card", "gap": 8, "children": form}));
    nodes
}

pub fn pick_items(merged: &[Merged], active: Option<&str>, absent: &HashSet<String>) -> Vec<Value> {
    let mut items: Vec<Value> = merged
        .iter()
        .map(|item| {
            let profile = &item.profile;
            let warn = if absent.contains(&profile.name) { "! " } else { "" };
            let mark = if active == Some(&profile.name) { " ✓" } else { "" };
            json!({
                "label": format!("{warn}{}{mark}", profile.name),
                "detail": format!("{} · {} ← {}", item.label, profile.cache, profile.compile_commands),
            })
        })
        .collect();
    items.push(json!({"label": MANAGE}));
    items
}
