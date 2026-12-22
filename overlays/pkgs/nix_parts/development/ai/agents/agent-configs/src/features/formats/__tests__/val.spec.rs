//! The shared Val tree: the recursion-friendly table view.

use crate::features::formats::Val;
use std::collections::BTreeMap;

#[test]
fn as_table_views_tables_and_rejects_everything_else() {
  let mut t = BTreeMap::new();
  t.insert("k".to_string(), Val::Int(1));
  assert_eq!(Val::Table(t).as_table().map(|t| t.len()), Some(1));
  assert!(Val::Str("x".into()).as_table().is_none());
  assert!(Val::Int(2).as_table().is_none());
  assert!(Val::Bool(true).as_table().is_none());
  assert!(Val::Float(1.0).as_table().is_none());
  assert!(Val::Raw("r".into()).as_table().is_none());
  assert!(Val::Array(vec![]).as_table().is_none());
}
