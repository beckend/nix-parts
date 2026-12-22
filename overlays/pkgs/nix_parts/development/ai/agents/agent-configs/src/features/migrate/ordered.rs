//! The order the source document states its entries in.
//!
//! The migrations emit the consumer's document in the source's order, not
//! in sorted order: the deno tools they replace walked the parsed JSON in
//! document order, and one of those orders is semantic — a provider's
//! `default_model` is its first model in the source.

use crate::features::formats::json::Ordered;
use std::collections::BTreeMap;

/// The order the source document states its entries in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SourceOrder {
  /// The provider slugs, in source order.
  pub providers: Vec<String>,
  /// The model ids per provider, in source order.
  pub models: BTreeMap<String, Vec<String>>,
  /// The variant modes per `<provider>/<model>`, in source order.
  pub variants: BTreeMap<String, Vec<String>>,
}

/// The members of an object, in source order.
fn members(value: &Ordered) -> &[(String, Ordered)] {
  match value {
    | Ordered::Object(entries) => entries,
    | _ => &[],
  }
}

/// The member of an object under `key`.
fn member<'a>(value: &'a Ordered, key: &str) -> Option<&'a Ordered> {
  members(value)
    .iter()
    .find(|(name, _)| name == key)
    .map(|(_, value)| value)
}

/// Read the source order out of the parsed source document.
#[must_use]
pub fn source_order(source: &Ordered) -> SourceOrder {
  let mut order = SourceOrder::default();
  let Some(providers) = member(source, "provider") else {
    return order;
  };
  for (slug, provider) in members(providers) {
    order.providers.push(slug.clone());
    let Some(models) = member(provider, "models") else {
      continue;
    };
    let mut model_ids = Vec::new();
    for (model_id, model) in members(models) {
      model_ids.push(model_id.clone());
      let Some(variants) = member(model, "variants") else {
        continue;
      };
      order.variants.insert(
        format!("{slug}/{model_id}"),
        members(variants).iter().map(|(mode, _)| mode.clone()).collect(),
      );
    }
    order.models.insert(slug.clone(), model_ids);
  }
  order
}
