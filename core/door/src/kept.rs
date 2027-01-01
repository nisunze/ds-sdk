//! What a part keeps between the calls of its `memo` commands.

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::{DocumentNeed, DocumentsIn, LayerIn, Needs};

/// What a part worked out from the layers it was handed, kept under each
/// layer's digest between the calls of its `memo` commands; past `most`
/// digests the least recently used goes. A host may drop the part's instance
/// at any moment, and with it everything kept here: the next call then asks
/// for the data again, and answers the same.
pub struct KeptLayers<T> {
    most: usize,
    kept: Vec<(String, Rc<T>)>,
}

impl<T> KeptLayers<T> {
    /// Nothing kept yet, and room for `most` digests (one at least).
    pub const fn new(most: usize) -> Self {
        Self {
            most,
            kept: Vec::new(),
        }
    }

    /// What `make` works out from the layer a call hands under `argument`
    /// (`layers` is the call's): what is
    /// kept under its digest, or made now from its data and kept. `Ok(None)`
    /// when the call hands no layer under that name. `Err(needs)` when the
    /// layer was handed by its digest alone and nothing is kept under it: the
    /// part answers those needs (`Reply { needs: Some(needs), ..}`) and the
    /// core calls again with the data. A core that hands no digest has it
    /// made each time, and nothing is kept.
    pub fn of(
        &mut self,
        layers: &BTreeMap<String, LayerIn>,
        argument: &str,
        make: impl FnOnce(&LayerIn) -> T,
    ) -> Result<Option<Rc<T>>, Needs> {
        let Some(layer) = layers.get(argument) else {
            return Ok(None);
        };
        let Some(digest) = layer.sha256.as_deref() else {
            return Ok(Some(Rc::new(make(layer))));
        };
        if let Some(at) = self.kept.iter().position(|(held, _)| held == digest) {
            let found = self.kept.remove(at);
            let made = Rc::clone(&found.1);
            self.kept.push(found);
            return Ok(Some(made));
        }
        if layer.geojson.is_null() {
            return Err(Needs {
                layers: vec![argument.to_owned()],
                ..Needs::default()
            });
        }
        let made = Rc::new(make(layer));
        self.kept.push((digest.to_owned(), Rc::clone(&made)));
        if self.kept.len() > self.most.max(1) {
            self.kept.remove(0);
        }
        Ok(Some(made))
    }
}

/// The documents of `stream` a call was handed by their digest alone: what
/// a part that kept nothing under those digests answers in
/// `needs.documents`, to be called again with them whole.
pub fn withheld(documents: &DocumentsIn, stream: &str) -> Vec<DocumentNeed> {
    documents
        .get(stream)
        .into_iter()
        .flatten()
        .filter(|(_, document)| document.as_ref().is_some_and(|held| held.by_digest))
        .map(|(key, _)| DocumentNeed::new(stream.to_owned(), key.clone()))
        .collect()
}

/// What a part worked out, kept under a key of its own making (the digests
/// of the documents it was worked out from, joined) between the calls of its
/// `memo` commands; past `most` keys the least recently used goes. A host
/// may drop the part's instance at any moment, and with it everything kept
/// here: the next call then asks for the documents again, and answers the
/// same.
pub struct Kept<T> {
    most: usize,
    kept: Vec<(String, Rc<T>)>,
}

impl<T> Kept<T> {
    /// Nothing kept yet, and room for `most` keys (one at least).
    pub const fn new(most: usize) -> Self {
        Self {
            most,
            kept: Vec::new(),
        }
    }

    /// What is kept under `key`, made the most recently used.
    pub fn get(&mut self, key: &str) -> Option<Rc<T>> {
        let at = self.kept.iter().position(|(held, _)| held == key)?;
        let found = self.kept.remove(at);
        let made = Rc::clone(&found.1);
        self.kept.push(found);
        Some(made)
    }

    /// Keeps `made` under `key`, in place of what was there.
    pub fn put(&mut self, key: &str, made: T) -> Rc<T> {
        self.kept.retain(|(held, _)| held != key);
        let made = Rc::new(made);
        self.kept.push((key.to_owned(), Rc::clone(&made)));
        if self.kept.len() > self.most.max(1) {
            self.kept.remove(0);
        }
        made
    }
}
