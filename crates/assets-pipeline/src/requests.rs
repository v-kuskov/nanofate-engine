//! The requests that the processors of one Bundle make, and the parts that
//! answer them.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Mutex, MutexGuard},
};

use assets::{AssetId, file::Part};

use crate::dependency::Member;

/// The requests of one Bundle, and the parts that answer them.
///
/// The value owns one rule: a Bundle holds one part per Asset Id. A request
/// claims its id under the lock that writes the request set, so a second
/// request of that id enters no request set. A part claims its id as well, so a
/// request that a Root Asset answers enters no request set either. The drain
/// therefore holds no claim of its own: it takes a request, packs it, and
/// finishes it.
///
/// Every Dependency Context of one Bundle shares one request set, including the
/// context of a Member, so the rule holds for the whole Bundle.
pub(crate) struct Requests {
    state: Mutex<State>,
}

/// What the requests of one Bundle hold.
struct State {
    /// The requests that no Task packs yet, in ascending Asset Id order.
    pending: BTreeMap<AssetId, Member>,
    /// Every Asset Id that a part answers or that a Task packs.
    claimed: BTreeSet<AssetId>,
    /// The parts that answer the claimed Asset Ids.
    parts: BTreeMap<AssetId, Part>,
}

impl Requests {
    /// Returns the request set of one Bundle, which holds no request and no
    /// part.
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            state: Mutex::new(State {
                pending: BTreeMap::new(),
                claimed: BTreeSet::new(),
                parts: BTreeMap::new(),
            }),
        }
    }

    /// Records the request of `id` for `member`, and returns `Some(id)` when
    /// no other part answers that id.
    ///
    /// Returns `None` when a Root Asset answers `id`, and when a Task already
    /// packs it. The set then holds no request of `id`, so one id packs once.
    /// The request enters the set only after the claim succeeds, so no second
    /// request can leave it.
    pub(crate) fn record(&self, id: AssetId, member: Member) -> Option<AssetId> {
        let mut state = self.state();
        if !state.claimed.insert(id) {
            return None;
        }
        state.pending.insert(id, member);
        Some(id)
    }

    /// Returns the request of the lowest pending Asset Id, in ascending order.
    ///
    /// The claim of that id stays, so a request that a Task records for the
    /// same id while it packs returns `None`.
    pub(crate) fn take(&self) -> Option<(AssetId, Member)> {
        self.state().pending.pop_first()
    }

    /// Adds the part that answers `id`, and claims `id`.
    ///
    /// A part answers one id, so this method also takes out a pending request of
    /// that id. A Root Asset answers its id before any Task packs it, so the
    /// request that an earlier Root Asset made for that id never packs.
    ///
    /// # Panics
    ///
    /// Panics when a part already answers `id`. The set claims an id once, so
    /// one id reaches this method once.
    pub(crate) fn finish(&self, id: AssetId, part: Part) {
        let mut state = self.state();
        assert!(
            state.parts.insert(id, part).is_none(),
            "two parts answer one request"
        );
        state.claimed.insert(id);
        state.pending.remove(&id);
    }

    /// Returns the parts that answer the requests of this Bundle, and leaves the
    /// set without a part.
    pub(crate) fn parts(&self) -> BTreeMap<AssetId, Part> {
        std::mem::take(&mut self.state().parts)
    }

    /// Returns the number of requests that no part answers yet.
    pub(crate) fn request_count(&self) -> usize {
        self.state().pending.len()
    }

    /// Returns the state of this request set.
    ///
    /// # Panics
    ///
    /// Panics when the lock is poisoned, which is a Task that panicked while it
    /// held the set.
    fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .expect("no task panics while it holds the request set of a bundle")
    }
}

#[cfg(test)]
mod tests {
    use assets::{AssetId, ModelCollectionAsset, file::Part};
    use image::{DynamicImage, RgbaImage};

    use super::Requests;
    use crate::content::ImageContent;
    use crate::dependency::Member;
    use crate::processor::{ImageProcessor, ImageSettings};

    /// Returns the Asset Id that names one test asset.
    fn id(name: &str) -> AssetId {
        AssetId::of(&[name.as_bytes()])
    }

    /// Returns one decoded image, so a test names the request of an Asset Id.
    fn member(name: &str) -> Member {
        Member::Decoded {
            name: name.to_owned(),
            processor: ImageProcessor::new(ImageSettings::default()),
            content: ImageContent::from(DynamicImage::ImageRgba8(RgbaImage::from_pixel(
                1,
                1,
                image::Rgba([1, 2, 3, 255]),
            ))),
        }
    }

    /// Returns the payload that a test finishes an Asset Id with.
    fn part() -> Part {
        Part::new(&ModelCollectionAsset { models: Vec::new() }).expect("the payload packs")
    }

    /// A Task packs an id while it runs, so a request for that id arrives
    /// between the take and the finish. That request enters no request set.
    #[test]
    fn a_request_that_a_task_packs_enters_no_request_set() {
        let requests = Requests::new();
        let one = id("one");

        assert_eq!(
            requests.record(one, member("first")),
            Some(one),
            "the first request claims its id"
        );
        assert_eq!(
            requests.take().map(|(taken, _)| taken),
            Some(one),
            "the drain takes the request"
        );
        assert_eq!(
            requests.record(one, member("second")),
            None,
            "a Task that packs an id keeps a second request out"
        );
        assert!(
            requests.take().is_none(),
            "the second request enters no request set"
        );
    }

    /// A Root Asset answers its id without a request, so a request for that id
    /// enters no request set.
    #[test]
    fn a_request_that_a_root_asset_answers_enters_no_request_set() {
        let requests = Requests::new();
        let hero = id("hero");

        requests.finish(hero, part());

        assert_eq!(
            requests.record(hero, member("asked")),
            None,
            "the part of the Root Asset claims the id"
        );
        assert!(
            requests.take().is_none(),
            "the request enters no request set"
        );
        assert_eq!(
            requests.parts().len(),
            1,
            "the part of the Root Asset answers the id"
        );
    }

    /// A Root Asset answers an id that an earlier Root Asset requested, so the
    /// part of the second one takes that request out of the set.
    #[test]
    fn a_part_that_answers_a_pending_request_takes_that_request_out() {
        let requests = Requests::new();
        let hero = id("hero");

        assert_eq!(
            requests.record(hero, member("asked")),
            Some(hero),
            "the request claims its id"
        );
        requests.finish(hero, part());

        assert!(
            requests.take().is_none(),
            "the part takes the request out of the set"
        );
        assert_eq!(requests.parts().len(), 1, "one part answers the id");
    }

    /// The drain packs the lowest pending id first, so the layout of a Bundle
    /// depends on the ids alone.
    #[test]
    fn the_drain_takes_the_lowest_pending_id_first() {
        let requests = Requests::new();
        let mut ids = [id("c"), id("a"), id("b")];

        for name in ids {
            requests.record(name, member("asked"));
        }
        ids.sort_unstable();

        let taken: Vec<AssetId> =
            std::iter::from_fn(|| requests.take().map(|(taken, _)| taken)).collect();

        assert_eq!(
            taken, ids,
            "the drain takes the requests in ascending id order"
        );
    }
}
