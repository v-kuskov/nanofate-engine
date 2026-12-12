// SPDX-License-Identifier: GPL-3.0-or-later

//! The requests that the processors of one Bundle make, and the parts that
//! answer them.

use std::collections::{BTreeMap, BTreeSet};

use parking_lot::{Mutex, MutexGuard};

use assets::{AssetId, file::Part};

use crate::dependency::Member;

/// The requests of one Bundle, and the parts that answer them.
///
/// The value owns one rule: a Bundle holds one part per Asset Id. A request
/// claims its id under the lock that writes the request set. A second request
/// of that id then enters no request set. A part claims its id as well. A
/// request that a Root Asset answers then enters no request set either.
///
/// Every Dependency Context of one Bundle shares one request set, including the
/// context of a Member, so the rule holds for the whole Bundle.
///
/// The set hands out the requests that no part answers yet, one at a time, in
/// ascending Asset Id order, so the cook turns them into the Tasks of its next
/// wave and the order of the Bundle follows from the ids alone. The set holds no
/// Task of its own, so it never waits for one.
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
    /// The Asset Ids that the cook kept, because the Bundle Record of the Bundle
    /// holds them as current.
    kept: BTreeSet<AssetId>,
    /// The Asset Ids of the Members that failed to pack, and that the Cook Mode
    /// keeps as the last cook left them.
    failed: BTreeSet<AssetId>,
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
                kept: BTreeSet::new(),
                failed: BTreeSet::new(),
            }),
        }
    }

    /// Records the request of `id` for `member`, when no part answers that id
    /// and no Task packs it yet.
    ///
    /// The set holds no request of `id` when a Root Asset answers it, and when a
    /// Task already packs it. One id then packs once. The request enters the set
    /// only after the claim succeeds, so no second request can leave it.
    pub(crate) fn record(&self, id: AssetId, member: Member) {
        let mut state = self.state();
        if !state.claimed.insert(id) {
            return;
        }
        state.pending.insert(id, member);
    }

    /// Returns the next Member that no part answers yet, in ascending Asset Id
    /// order, and `None` when no Member is pending.
    ///
    /// The set claims an id as the request enters it, so the Member that this
    /// method returns enters no further request set, and a request that a Task
    /// records for the same id while it packs it adds nothing.
    pub(crate) fn take(&self) -> Option<(AssetId, Member)> {
        self.state().pending.pop_first()
    }

    /// Adds the part that answers `id`, and claims `id`.
    ///
    /// A Root Asset answers its id before any Task packs it. The claim of the id
    /// keeps a request for it out of the set. A Member that asks for the id of a
    /// Root Asset then packs nothing.
    ///
    /// # Panics
    ///
    /// Panics when a part already answers `id`. The set claims an id once. A
    /// second part is then a defect of the set, and not a failure of the Bundle.
    pub(crate) fn finish(&self, id: AssetId, part: Part) {
        let mut state = self.state();
        let displaced = state.add(id, part);
        drop(state);
        assert!(
            displaced.is_none(),
            "two parts answer the asset id {id}, and a bundle holds one entry per Asset Id"
        );
    }

    /// Records that the cook kept the Member of `id`.
    ///
    /// The id stays claimed, so a second request for it enters no request set, and
    /// the set holds no part for it: the form keeps the bytes that the last cook
    /// wrote for that Member.
    pub(crate) fn keep(&self, id: AssetId) {
        self.state().keep(id);
    }

    /// Records that the Member of `id` failed to pack.
    ///
    /// The id stays claimed and the set holds no part for it, so the form keeps
    /// the bytes that the last cook wrote for that Member, and no second request
    /// for the id packs. The cook goes on, because the Bundle of a Member that
    /// fails still holds the Members that did not.
    pub(crate) fn fail(&self, id: AssetId) {
        let mut state = self.state();
        state.claimed.insert(id);
        state.failed.insert(id);
        state.pending.remove(&id);
    }

    /// Returns the Asset Ids of the Members that failed to pack, in ascending
    /// order, and leaves the set without one.
    pub(crate) fn failed(&self) -> BTreeSet<AssetId> {
        std::mem::take(&mut self.state().failed)
    }

    /// Returns the parts that answer the requests of this Bundle, and leaves the
    /// set without a part.
    pub(crate) fn parts(&self) -> BTreeMap<AssetId, Part> {
        std::mem::take(&mut self.state().parts)
    }

    /// Returns the Asset Ids that the cook kept, in ascending order, and leaves the
    /// set without one.
    pub(crate) fn kept(&self) -> BTreeSet<AssetId> {
        std::mem::take(&mut self.state().kept)
    }

    /// Returns the number of requests that no part answers yet.
    pub(crate) fn request_count(&self) -> usize {
        self.state().pending.len()
    }

    /// Returns the state of this request set.
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock()
    }
}

impl State {
    /// Adds the part that answers `id`, and claims `id`.
    ///
    /// A part answers one id, so this method also takes out a pending request of
    /// that id. A Root Asset answers its id before any Task packs it, so the
    /// request that an earlier Root Asset made for that id never packs.
    ///
    /// Keeps `id`: claims it, counts it as kept, and takes out a pending request
    /// of that id.
    ///
    /// A Root Asset that a cook kept answers its id here, and so does a Task that
    /// kept its Member, so no request for that id packs.
    fn keep(&mut self, id: AssetId) {
        self.claimed.insert(id);
        self.kept.insert(id);
        self.pending.remove(&id);
    }

    /// Returns the part that already answered `id`, when one does. The set claims
    /// an id once, so a returned part is a defect of the set.
    fn add(&mut self, id: AssetId, part: Part) -> Option<Part> {
        let displaced = self.parts.insert(id, part);
        self.claimed.insert(id);
        self.pending.remove(&id);
        displaced
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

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

        requests.record(one, member("first"));
        assert_eq!(
            requests.request_count(),
            1,
            "the first request claims its id"
        );
        assert_eq!(
            requests.take().map(|(taken, _)| taken),
            Some(one),
            "the set hands out the request"
        );
        requests.record(one, member("second"));
        assert!(
            requests.take().is_none(),
            "a Task that packs an id keeps a second request out"
        );
        requests.finish(one, part());
        assert!(
            requests.take().is_none(),
            "the part answers the id and no request remains"
        );
        assert_eq!(requests.parts().len(), 1, "one part answers the id");
    }

    /// A Root Asset answers its id without a request, so a request for that id
    /// enters no request set.
    #[test]
    fn a_request_that_a_root_asset_answers_enters_no_request_set() {
        let requests = Requests::new();
        let hero = id("hero");

        requests.finish(hero, part());

        requests.record(hero, member("asked"));
        assert_eq!(
            requests.request_count(),
            0,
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

        requests.record(hero, member("asked"));
        assert_eq!(requests.request_count(), 1, "the request claims its id");
        requests.finish(hero, part());

        assert!(
            requests.take().is_none(),
            "the part takes the request out of the set"
        );
        assert_eq!(requests.parts().len(), 1, "one part answers the id");
    }

    /// The set hands out the lowest pending id first, so the layout of a Bundle
    /// depends on the ids alone.
    #[test]
    fn the_set_takes_the_lowest_pending_id_first() {
        let requests = Requests::new();
        let mut ids = [id("c"), id("a"), id("b")];

        for name in ids {
            requests.record(name, member("asked"));
        }
        ids.sort_unstable();

        let mut taken = Vec::new();
        while let Some((taken_id, _)) = requests.take() {
            taken.push(taken_id);
        }

        assert_eq!(
            taken, ids,
            "the set takes the requests in ascending id order"
        );
        assert!(requests.take().is_none(), "the set then holds no request");
    }

    /// A request that arrives after the set looked empty is the next request, so
    /// a Bundle loses no work that a Task of the wave records.
    #[test]
    fn a_request_that_arrives_after_the_set_emptied_is_taken_next() {
        let requests = Requests::new();
        let one = id("one");
        let two = id("two");

        requests.record(one, member("asked"));
        requests.take();
        assert!(
            requests.take().is_none(),
            "the set holds no request before another arrives"
        );

        requests.record(two, member("later"));
        assert_eq!(
            requests.take().map(|(taken, _)| taken),
            Some(two),
            "the request that arrives later still packs"
        );
    }

    /// Two parts of one Asset Id are a defect of the set. The set then raises a
    /// panic that names the id, and it still answers after that panic.
    #[test]
    fn two_parts_of_one_asset_id_raise_a_panic() {
        let requests = Requests::new();
        let one = id("one");

        requests.finish(one, part());

        let raised = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            requests.finish(one, part());
        }));
        let payload = match raised {
            Ok(()) => panic!("the set raises the second part"),
            Err(payload) => payload,
        };
        let message = payload
            .downcast_ref::<String>()
            .expect("the payload is a message");
        assert!(
            message.contains("two parts answer the asset id"),
            "the payload names the defect: {message}"
        );
        assert!(
            message.contains(&one.to_string()),
            "the payload names the Asset Id: {message}"
        );
        assert_eq!(
            requests.request_count(),
            0,
            "the set answers after the panic, so the lock survived"
        );
    }

    /// A Member that a Task kept, and a Member that failed, hold no part, and
    /// neither leaves a request behind.
    #[test]
    fn a_member_that_a_task_kept_or_failed_holds_no_part() {
        let requests = Requests::new();
        let kept = id("kept");
        let failed = id("failed");

        requests.record(kept, member("kept"));
        requests.record(failed, member("failed"));
        assert_eq!(requests.request_count(), 2, "both requests claim their ids");

        requests.keep(kept);
        requests.fail(failed);

        assert!(requests.take().is_none(), "neither request is pending");
        assert!(requests.parts().is_empty(), "neither Member holds a part");
        assert_eq!(
            requests.kept(),
            BTreeSet::from([kept]),
            "the cook kept one Member"
        );
        assert_eq!(
            requests.failed(),
            BTreeSet::from([failed]),
            "one Member failed"
        );
    }
}
