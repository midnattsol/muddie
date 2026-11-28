//! What scripts set for all, as the map learning or a group's volume: each
//! script keeps its own, the last to set it has its way, and when it goes,
//! the one before has its own again. One script taking over what another
//! set never loses what the other set.

/// What each script set of one thing, the last set last.
#[derive(Debug, Clone)]
pub(crate) struct Layers<T>(Vec<(String, T)>);

impl<T> Default for Layers<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T: PartialEq> Layers<T> {
    /// `owner` sets it to `value`: its own, over every other.
    pub(crate) fn set(&mut self, owner: &str, value: T) {
        self.0.retain(|(by, _)| by != owner);
        self.0.push((owner.to_owned(), value));
    }

    /// What it is now: what the last script to set it set, if any did.
    pub(crate) fn now(&self) -> Option<&T> {
        self.0.last().map(|(_, value)| value)
    }

    /// Takes away what `owner` set: whether that changes what it is now.
    pub(crate) fn unset(&mut self, owner: &str) -> bool {
        let was_its = self.0.last().is_some_and(|(by, _)| by == owner);
        self.0.retain(|(by, _)| by != owner);
        was_its
    }

    /// Forgets what every script set, as the player choosing over them.
    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }
}

/// What each script set of things known by name, as groups of sounds.
#[derive(Debug, Clone)]
pub(crate) struct Named<T>(Vec<(String, Layers<T>)>);

impl<T> Default for Named<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T: PartialEq> Named<T> {
    /// `owner` sets `name` to `value`.
    pub(crate) fn set(&mut self, owner: &str, name: &str, value: T) {
        match self.0.iter_mut().find(|(known, _)| known == name) {
            Some((_, layers)) => layers.set(owner, value),
            None => {
                let mut layers = Layers::default();
                layers.set(owner, value);
                self.0.push((name.to_owned(), layers));
            }
        }
    }

    /// What `name` is now, if a script set it.
    pub(crate) fn now(&self, name: &str) -> Option<&T> {
        (self.0.iter())
            .find(|(known, _)| known == name)
            .and_then(|(_, layers)| layers.now())
    }

    /// Takes away what `owner` set of `name`: whether that changes it.
    pub(crate) fn unset(&mut self, owner: &str, name: &str) -> bool {
        let changed = (self.0.iter_mut())
            .find(|(known, _)| known == name)
            .is_some_and(|(_, layers)| layers.unset(owner));
        self.0.retain(|(_, layers)| layers.now().is_some());
        changed
    }

    /// Takes away all `owner` set: the names whose value that changes.
    pub(crate) fn unset_all(&mut self, owner: &str) -> Vec<String> {
        let changed: Vec<String> = (self.0.iter_mut())
            .filter_map(|(name, layers)| layers.unset(owner).then(|| name.clone()))
            .collect();
        self.0.retain(|(_, layers)| layers.now().is_some());
        changed
    }

    /// Each name, as it is now, in the order they were first set.
    pub(crate) fn all(&self) -> impl Iterator<Item = (&str, &T)> {
        (self.0.iter()).filter_map(|(name, layers)| Some((name.as_str(), layers.now()?)))
    }
}
