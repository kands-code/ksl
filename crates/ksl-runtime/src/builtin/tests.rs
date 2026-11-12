//! builtin 模块测试.

use std::collections::HashSet;

use ksl_catalog::builtin::{self, signature, symbol};
use ksl_catalog::capability::Capabilities;

use super::*;

#[test]
fn registry_ids_names_and_purity_match() {
    let ids: Vec<_> = BuiltinId::all().collect();
    let specs: Vec<_> = builtin::specs().collect();
    assert_eq!(ids.len(), specs.len());
    let mut seen = HashSet::new();
    for (id, entry) in ids.into_iter().zip(specs) {
        let symbol = symbol(id);
        assert_eq!(symbol.as_str(), entry.name);
        assert!(seen.insert(symbol.clone()), "重复内置名: {}", entry.name);
        assert_eq!(ksl_catalog::builtin::id(&symbol), Some(id));
        assert_eq!(ksl_catalog::builtin::name(id), entry.name);
        assert_eq!(
            ksl_catalog::builtin::is_pure(id),
            entry.kind == builtin::BuiltinKind::Pure
        );
    }
}

#[test]
fn capability_filter_matches_id_groups() {
    let ids: Vec<_> = BuiltinId::all().collect();
    let specs: Vec<_> = builtin::specs().collect();
    for (id, entry) in ids.into_iter().zip(specs) {
        let symbol = symbol(id);
        assert!(signature(&symbol, Capabilities::all()).is_some());
        let core = !matches!(id, BuiltinId::Graphics(_) | BuiltinId::Audio(_));
        assert_eq!(
            signature(&symbol, Capabilities::none()).is_some(),
            core,
            "能力过滤与编号分组不一致: {}",
            entry.name
        );
    }
}
