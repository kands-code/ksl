//! 彩虹括号查询与语法的括号归属一致性.
//!
//! Helix 只给作用域节点的直接子括号着色, 因此每个直接包含括号的规则
//! 都必须登记为 `@rainbow.scope`, 且查询必须覆盖语法用到的全部括号.

use std::collections::BTreeSet;

use serde_json::Value;
use tree_sitter::{Language, Query};

/// 语法描述.
const GRAMMAR: &str = include_str!("../src/grammar.json");

/// 彩虹括号查询.
const RAINBOWS: &str = ksl_treesitter::RAINBOWS_QUERY;

fn is_bracket(text: &str) -> bool {
    matches!(text, "(" | ")" | "[" | "]" | "{" | "}")
}

/// 收集规则直接包含的括号; 不穿过子规则.
fn collect_brackets(rule: &Value, out: &mut BTreeSet<String>) {
    match rule["type"].as_str().expect("规则缺少类型") {
        "STRING" => {
            let value = rule["value"].as_str().expect("字符串缺少值");
            if is_bracket(value) {
                out.insert(value.to_string());
            }
        },
        "SYMBOL" | "PATTERN" | "BLANK" | "TOKEN" => {},
        "SEQ" | "CHOICE" => {
            for member in rule["members"].as_array().expect("序列缺少成员") {
                collect_brackets(member, out);
            }
        },
        "REPEAT" | "FIELD" | "ALIAS" => collect_brackets(&rule["content"], out),
        kind => panic!("未知规则类型: {kind}"),
    }
}

/// 直接包含括号的规则名与语法用到的括号.
fn grammar_brackets(grammar: &Value) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut owners = BTreeSet::new();
    let mut brackets = BTreeSet::new();
    for (name, rule) in grammar["rules"].as_object().expect("rules 不是对象") {
        let mut direct = BTreeSet::new();
        collect_brackets(rule, &mut direct);
        if !direct.is_empty() {
            assert!(
                !name.starts_with('_'),
                "隐藏规则 {name} 直接包含括号; 测试需处理内联"
            );
            owners.insert(name.clone());
            brackets.extend(direct);
        }
    }
    (owners, brackets)
}

/// 查询中登记的作用域节点.
fn query_scopes() -> BTreeSet<String> {
    let tail = RAINBOWS
        .rsplit_once("@rainbow.scope")
        .expect("缺少 @rainbow.scope")
        .0;
    let block = &tail[tail.rfind('[').expect("缺少作用域列表") + 1..];
    block
        .split('(')
        .skip(1)
        .map(|part| part.split(')').next().expect("括号不配对").trim())
        .filter(|name| !name.is_empty())
        .map(ToString::to_string)
        .collect()
}

/// 查询中捕获的括号.
fn query_brackets() -> BTreeSet<String> {
    let line = RAINBOWS
        .lines()
        .find(|line| line.trim_start().starts_with('[') && line.contains("@rainbow.bracket"))
        .expect("缺少括号捕获");
    line.split('"')
        .skip(1)
        .step_by(2)
        .map(ToString::to_string)
        .collect()
}

#[test]
fn rainbow_query_matches_grammar() {
    let language: Language = ksl_treesitter::LANGUAGE.into();
    Query::new(&language, RAINBOWS).expect("编译彩虹括号查询失败");

    let grammar: Value = serde_json::from_str(GRAMMAR).expect("解析 grammar.json 失败");
    let (owners, brackets) = grammar_brackets(&grammar);
    assert_eq!(query_scopes(), owners, "作用域节点与括号父节点不一致");
    assert_eq!(query_brackets(), brackets, "括号捕获与语法不一致");
}
