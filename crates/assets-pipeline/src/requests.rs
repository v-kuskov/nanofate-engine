// SPDX-License-Identifier: GPL-3.0-or-later

//! The requests that the processors of one Bundle make, and the parts that
//! answer them.

use std::{
    any::Any,
    collections::{BTreeMap, BTreeSet},
    future::poll_fn,
    task::{Poll, Waker},
};

use parking_lot::{Mutex, MutexGuard};

use assets::{AssetId, file::Part};

use crate::{cook::CookError, dependency::Member};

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
/// The set owns the drain as well. It gives out one request at a time. It counts
/// the requests that a Task packs, and it tells the drain when to stop. The drain
/// takes a request as soon as the set holds one, so no Task waits for another
/// Task. It waits for a request without a blocking call, so a Bundle finishes on
/// one Worker.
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
    /// The Asset Ids that a Task packs and no part answers yet.
    in_flight: BTreeSet<AssetId>,
    /// The first reason that a Task gave for a request that it did not pack.
    failure: Option<CookError>,
    /// The payload of the first Task that panicked.
    panic: Option<Box<dyn Any + Send + 'static>>,
    /// The drains that wait for the next request.
    waiters: Vec<Waker>,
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
                in_flight: BTreeSet::new(),
                failure: None,
                panic: None,
                waiters: Vec::new(),
            }),
        }
    }

    /// Records the request of `id` for `member`, when no part answers that id
    /// and no Task packs it yet.
    ///
    /// The set holds no request of `id` when a Root Asset answers it, and when a
    /// Task already packs it. One id then packs once. The request enters the set
    /// only after the claim succeeds, so no second request can leave it.
    ///
    /// Wakes the drain when the request enters the set. The drain waits for a
    /// request as soon as the set looks empty.
    pub(crate) fn record(&self, id: AssetId, member: Member) {
        let mut state = self.state();
        if !state.claimed.insert(id) {
            return;
        }
        state.pending.insert(id, member);
        wake(state);
    }

    /// Returns the next request of this Bundle, and waits while a Task packs
    /// one.
    ///
    /// Returns `None` when no request is pending and no Task packs one, so the
    /// Bundle holds every part that it needs. The drain stops there and not
    /// before, so a request that a Task records after the set looked empty still
    /// packs.
    ///
    /// Returns the reason that the first Task gave for a request that it did not
    /// pack, after the Tasks that still pack one settle. The drain starts no
    /// work after that reason arrives, so the error is never lost and never
    /// overtaken by new work.
    ///
    /// # Panics
    ///
    /// Panics when a Task panicked. The panic ends the flight of the Task, so the
    /// drain never waits for a Task that will not return, and it raises the
    /// payload of that panic here.
    pub(crate) async fn next(&self) -> Result<Option<(AssetId, Member)>, CookError> {
        poll_fn(|context| self.poll_next(context.waker())).await
    }

    /// Returns what the drain does next, without waiting for it.
    fn poll_next(&self, waker: &Waker) -> Poll<Result<Option<(AssetId, Member)>, CookError>> {
        let mut state = self.state();

        if state.panic.is_some() || state.failure.is_some() {
            // A Task panicked or failed, so the drain starts no further work. It
            // waits for the Tasks that still pack a request, and it then reports
            // the panic or the failure. A panic comes first, because a
            // programmer error is not a data error.
            if !state.in_flight.is_empty() {
                state.waiters.push(waker.clone());
                return Poll::Pending;
            }
            if let Some(payload) = state.panic.take() {
                drop(state);
                std::panic::resume_unwind(payload);
            }
            let error = state.failure.take().expect("the set holds a failure");
            return Poll::Ready(Err(error));
        }

        if let Some(request) = state.take() {
            return Poll::Ready(Ok(Some(request)));
        }

        if state.in_flight.is_empty() {
            return Poll::Ready(Ok(None));
        }

        state.waiters.push(waker.clone());
        Poll::Pending
    }

    /// Records what a Task gives back for the request of `id`, and ends the
    /// flight of that request.
    ///
    /// The first reason that a Task fails, and the first payload of a Task that
    /// panics, stay in the set, so the drain reports one failure of one Bundle
    /// and never loses it. Every reason after that one falls away, because a
    /// Bundle fails once.
    pub(crate) fn settle(
        &self,
        id: AssetId,
        outcome: std::thread::Result<Result<Part, CookError>>,
    ) {
        let mut state = self.state();
        match outcome {
            Ok(Ok(part)) => {
                if state.add(id, part).is_some() {
                    state.panic.get_or_insert_with(|| two_parts(id));
                }
            }
            Ok(Err(error)) => {
                state.failure.get_or_insert(error);
            }
            Err(payload) => {
                state.panic.get_or_insert(payload);
            }
        }
        state.in_flight.remove(&id);
        wake(state);
    }

    /// Adds the part that answers `id`, and claims `id`.
    ///
    /// A Root Asset answers its id before any Task packs it. The set counts no
    /// flight for that id. The claim of the id keeps a request for it out of the
    /// set. A Member that asks for the id of a Root Asset then packs nothing.
    ///
    /// The next request raises a panic when a part already answers `id`. The set
    /// claims an id once. A second part is then a defect of the set, and not a
    /// failure of the Bundle.
    pub(crate) fn finish(&self, id: AssetId, part: Part) {
        let mut state = self.state();
        if state.add(id, part).is_some() {
            state.panic.get_or_insert_with(|| two_parts(id));
        }
        wake(state);
    }

    /// Records that the cook kept the Member of `id`, and ends the flight of that
    /// request.
    ///
    /// The id stays claimed, so a second request for it enters no request set, and
    /// the set holds no part for it: the form keeps the bytes that the last cook
    /// wrote for that Member.
    pub(crate) fn keep(&self, id: AssetId) {
        let mut state = self.state();
        state.keep(id);
        state.in_flight.remove(&id);
        wake(state);
    }

    /// Records that the Member of `id` failed to pack, and ends the flight of
    /// that request.
    ///
    /// The id stays claimed and the set holds no part for it, so the form keeps
    /// the bytes that the last cook wrote for that Member, and no second request
    /// for the id packs. The drain goes on, because the Bundle of a Member that
    /// fails still holds the Members that did not.
    pub(crate) fn fail(&self, id: AssetId) {
        let mut state = self.state();
        state.claimed.insert(id);
        state.failed.insert(id);
        state.pending.remove(&id);
        state.in_flight.remove(&id);
        wake(state);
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

    /// Returns the number of requests that no part answers yet: the pending
    /// requests and the requests in flight.
    pub(crate) fn request_count(&self) -> usize {
        let state = self.state();
        state.pending.len() + state.in_flight.len()
    }

    /// Returns the state of this request set.
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock()
    }
}

impl State {
    /// Takes the lowest pending request, and counts it as in flight.
    ///
    /// The claim of that id stays. A request that a Task records for the same id
    /// while it packs therefore enters no request set.
    fn take(&mut self) -> Option<(AssetId, Member)> {
        let (id, member) = self.pending.pop_first()?;
        self.in_flight.insert(id);
        Some((id, member))
    }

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

/// Returns the payload of the panic for two parts of one Asset Id.
///
/// The set claims an id once, so no id reaches the parts twice. A second part is
/// a defect of the set, and not a failure of the Bundle that it packs.
fn two_parts(id: AssetId) -> Box<dyn Any + Send> {
    Box::new(format!(
        "two parts answer the asset id {id}, and a bundle holds one entry per Asset Id"
    ))
}

/// Wakes the drains that wait for the next request, and drops the lock of the
/// set first, so a drain that takes the lock at once does not wait for this call
/// to return.
fn wake(mut state: MutexGuard<'_, State>) {
    let waiters = std::mem::take(&mut state.waiters);
    drop(state);
    for waker in waiters {
        waker.wake();
    }
}

#[cfg(test)]
mod tests {
    use std::{
        future::Future,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        task::{Context, Poll, Wake, Waker},
    };

    use assets::{AssetId, ModelCollectionAsset, file::Part};
    use image::{DynamicImage, RgbaImage};
    use vfs::VfsPath;

    use super::Requests;
    use crate::content::ImageContent;
    use crate::cook::CookError;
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

    /// Returns the reason that a test fails a request with.
    fn failure() -> CookError {
        CookError::NameLength {
            config: VfsPath::new("/bundles/one.toml").expect("the path holds"),
            len: 2,
            limit: 1,
        }
    }

    /// The waker that a test gives the drain, which records that the drain woke.
    #[derive(Default)]
    struct WakeFlag(AtomicBool);

    impl Wake for WakeFlag {
        fn wake(self: Arc<Self>) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    /// Returns a waker that records that the drain woke, and the flag that it
    /// sets.
    fn waker() -> (Waker, Arc<WakeFlag>) {
        let flag = Arc::new(WakeFlag::default());
        (Waker::from(Arc::clone(&flag)), flag)
    }

    /// Returns what the drain does next at once under `waker`, without waiting
    /// for it.
    fn next_with(
        requests: &Requests,
        waker: &Waker,
    ) -> Poll<Result<Option<(AssetId, Member)>, CookError>> {
        let mut context = Context::from_waker(waker);
        let mut next = std::pin::pin!(requests.next());
        next.as_mut().poll(&mut context)
    }

    /// Returns what the drain does next at once, without waiting for it.
    fn next(requests: &Requests) -> Poll<Result<Option<(AssetId, Member)>, CookError>> {
        next_with(requests, Waker::noop())
    }

    /// Returns what the set gives at once: the request, `None` when the set holds
    /// no request, or `Poll::Pending` when the set waits for a Task.
    fn take(requests: &Requests) -> Poll<Option<(AssetId, Member)>> {
        match next(requests) {
            Poll::Ready(Ok(request)) => Poll::Ready(request),
            Poll::Ready(Err(error)) => panic!("the set reports no failure: {error}"),
            Poll::Pending => Poll::Pending,
        }
    }

    /// Returns the request that the set gives at once, and panics when the set
    /// holds no request or waits for a Task.
    fn request(requests: &Requests) -> Option<(AssetId, Member)> {
        match take(requests) {
            Poll::Ready(request) => request,
            Poll::Pending => panic!("the set waits for a Task"),
        }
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
            request(&requests).map(|(taken, _)| taken),
            Some(one),
            "the drain takes the request"
        );
        requests.record(one, member("second"));
        assert!(
            matches!(take(&requests), Poll::Pending),
            "a Task that packs an id keeps a second request out"
        );
        requests.settle(one, Ok(Ok(part())));
        assert!(
            matches!(take(&requests), Poll::Ready(None)),
            "the part answers the id and no request remains"
        );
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
            matches!(take(&requests), Poll::Ready(None)),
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
            matches!(take(&requests), Poll::Ready(None)),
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

        let mut taken = Vec::new();
        while let Poll::Ready(Some((taken_id, _))) = take(&requests) {
            taken.push(taken_id);
        }

        assert_eq!(
            taken, ids,
            "the drain takes the requests in ascending id order"
        );
        assert!(
            matches!(next(&requests), Poll::Pending),
            "the drain then waits for the Tasks that pack the requests"
        );
    }

    /// A Task that packs a request counts as in flight, so the drain waits for
    /// it and stops only when no Task packs a request.
    #[test]
    fn a_request_that_a_task_packs_keeps_the_drain_waiting() {
        let requests = Requests::new();
        let one = id("one");

        requests.record(one, member("asked"));
        assert_eq!(
            request(&requests).map(|(taken, _)| taken),
            Some(one),
            "the drain takes the request"
        );
        assert_eq!(
            requests.request_count(),
            1,
            "the request in flight counts as one"
        );
        assert!(
            matches!(next(&requests), Poll::Pending),
            "the drain waits while a Task packs the request"
        );

        requests.settle(one, Ok(Ok(part())));
        assert!(
            matches!(next(&requests), Poll::Ready(Ok(None))),
            "the drain stops when no Task packs a request"
        );
    }

    /// A request that arrives while the drain waits is the next request, so a
    /// Bundle loses no work when the set looked empty.
    #[test]
    fn a_request_that_arrives_while_the_drain_waits_is_taken_next() {
        let requests = Requests::new();
        let one = id("one");
        let two = id("two");

        requests.record(one, member("asked"));
        request(&requests);
        assert!(
            matches!(next(&requests), Poll::Pending),
            "the drain waits while a Task packs the request"
        );

        requests.record(two, member("later"));
        assert_eq!(
            request(&requests).map(|(taken, _)| taken),
            Some(two),
            "the request that arrives later still packs"
        );
    }

    /// A request that arrives while the drain waits wakes the drain, so a lost
    /// wake cannot hang the cook.
    #[test]
    fn a_request_that_arrives_wakes_the_drain() {
        let requests = Requests::new();
        let one = id("one");
        let two = id("two");
        let (waker, woken) = waker();

        requests.record(one, member("asked"));
        request(&requests);
        assert!(
            matches!(next_with(&requests, &waker), Poll::Pending),
            "the drain waits while a Task packs the request"
        );
        assert!(
            !woken.0.load(Ordering::SeqCst),
            "the drain waits before any request arrives"
        );

        requests.record(two, member("later"));
        assert!(
            woken.0.load(Ordering::SeqCst),
            "the request wakes the drain"
        );
    }

    /// Two parts of one Asset Id are a defect of the set. The drain then raises
    /// a panic that names the id. The set still answers after that panic.
    #[test]
    fn two_parts_of_one_asset_id_raise_a_panic_in_the_drain() {
        let requests = Requests::new();
        let one = id("one");

        requests.finish(one, part());
        requests.settle(one, Ok(Ok(part())));

        let raised = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| next(&requests)));
        let payload = match raised {
            Ok(_) => panic!("the drain raises the second part"),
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

    /// A Task that fails stops the drain, and the drain reports the failure once
    /// the Tasks that still pack a request settle.
    #[test]
    fn a_failure_stops_the_drain_until_the_tasks_settle() {
        let requests = Requests::new();
        let one = id("one");
        let two = id("two");

        requests.record(one, member("asked"));
        requests.record(two, member("asked"));
        request(&requests);
        let (failed, _) = request(&requests).expect("the drain takes the second request");

        requests.settle(failed, Ok(Err(failure())));
        assert!(
            matches!(next(&requests), Poll::Pending),
            "the drain waits for the Task that still packs a request"
        );

        requests.record(id("three"), member("late"));
        assert!(
            matches!(next(&requests), Poll::Pending),
            "the drain starts no request after a failure"
        );

        requests.settle(one, Ok(Ok(part())));
        assert!(
            matches!(next(&requests), Poll::Ready(Err(_))),
            "the drain reports the failure once the Tasks settle"
        );
    }

    /// A Task that panics ends its flight, so the drain never waits for a Task
    /// that will not return, and it raises the payload of that panic.
    #[test]
    #[should_panic(expected = "the Task panicked")]
    fn a_task_that_panics_raises_the_panic_in_the_drain() {
        let requests = Requests::new();
        let one = id("one");

        requests.record(one, member("asked"));
        request(&requests);
        requests.settle(one, Err(Box::new("the Task panicked")));

        let _ = next(&requests);
    }
}
