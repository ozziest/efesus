use super::Resource;

/// An API version: `/{prefix}/{name}/..`. The name must be alphanumeric (`v1`, `beta`).
pub struct Version<S> {
    pub(crate) name: &'static str,
    pub(crate) resources: Vec<Resource<S>>,
}

impl<S: Send + Sync + 'static> Version<S> {
    pub fn new(name: &'static str) -> Self {
        Self { name, resources: Vec::new() }
    }

    pub fn resource(mut self, resource: Resource<S>) -> Self {
        self.resources.push(resource);
        self
    }
}
