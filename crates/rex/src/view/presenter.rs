use super::{RecordMap, View};
use crate::error::Halt;
use crate::http::Request;
use crate::record::Record;

/// The resolved output step of one route: the endpoint's view (or the resource's) plus the
/// version's maps for this endpoint kind. Built by `App::build()`.
#[derive(Clone, Debug, Default)]
pub(crate) struct Presenter {
    pub view: Option<View>,
    pub version_maps: Vec<RecordMap>,
}

impl Presenter {
    pub fn is_empty(&self) -> bool {
        self.view.as_ref().is_none_or(|v| v.hidden.is_empty() && v.maps.is_empty()) && self.version_maps.is_empty()
    }

    /// view maps → version maps → hide.
    pub fn apply(&self, mut record: Record, req: &Request) -> Result<Record, Halt> {
        if let Some(view) = &self.view {
            for map in &view.maps {
                record = map.apply(record, req)?;
            }
        }
        for map in &self.version_maps {
            record = map.apply(record, req)?;
        }
        if let Some(view) = &self.view {
            for column in &view.hidden {
                record.remove(*column);
            }
        }
        Ok(record)
    }

    pub fn apply_all(&self, records: &[Record], req: &Request) -> Result<Vec<Record>, Halt> {
        records.iter().map(|r| self.apply(r.clone(), req)).collect()
    }

    /// `--explain` detail.
    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        if let Some(view) = &self.view {
            let detail = view.describe();
            if !detail.is_empty() {
                parts.push(detail);
            }
        }
        if !self.version_maps.is_empty() {
            let names = self.version_maps.iter().map(RecordMap::name).collect::<Vec<_>>().join(", ");
            parts.push(format!("version map: {names}"));
        }
        parts.join(" · ")
    }
}
