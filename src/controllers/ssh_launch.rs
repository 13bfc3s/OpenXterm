use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HostKeyCheckId {
    session: String,
    generation: u64,
}

impl HostKeyCheckId {
    pub fn new(session: impl Into<String>, generation: u64) -> Self {
        Self {
            session: session.into(),
            generation,
        }
    }

    pub fn session(&self) -> &str {
        &self.session
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }
}

#[derive(Debug)]
enum HostKeyCheck<T> {
    Pending(HostKeyCheckId),
    Complete(Result<T, String>),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HostKeyCheckView<'a, T> {
    Pending,
    Complete(Result<&'a T, &'a str>),
}

#[derive(Debug)]
pub struct HostKeyCheckController<T> {
    next_generation: u64,
    checks: BTreeMap<String, HostKeyCheck<T>>,
}

impl<T> Default for HostKeyCheckController<T> {
    fn default() -> Self {
        Self {
            next_generation: 0,
            checks: BTreeMap::new(),
        }
    }
}

impl<T> HostKeyCheckController<T> {
    pub fn begin(&mut self, session: impl Into<String>) -> HostKeyCheckId {
        let session = session.into();
        self.next_generation = self.next_generation.wrapping_add(1);
        let id = HostKeyCheckId::new(session.clone(), self.next_generation);
        self.checks
            .insert(session, HostKeyCheck::Pending(id.clone()));
        id
    }

    pub fn complete(&mut self, id: HostKeyCheckId, result: Result<T, String>) -> bool {
        let Some(HostKeyCheck::Pending(current)) = self.checks.get(id.session()) else {
            return false;
        };
        if current != &id {
            return false;
        }
        self.checks
            .insert(id.session().to_string(), HostKeyCheck::Complete(result));
        true
    }

    pub fn invalidate(&mut self, session: &str) -> bool {
        self.checks.remove(session).is_some()
    }

    pub fn is_pending(&self, session: &str) -> bool {
        matches!(self.checks.get(session), Some(HostKeyCheck::Pending(_)))
    }

    pub fn is_empty(&self) -> bool {
        self.checks.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, HostKeyCheckView<'_, T>)> {
        self.checks.iter().map(|(session, check)| {
            let view = match check {
                HostKeyCheck::Pending(_) => HostKeyCheckView::Pending,
                HostKeyCheck::Complete(result) => {
                    HostKeyCheckView::Complete(result.as_ref().map_err(String::as_str))
                }
            };
            (session.as_str(), view)
        })
    }

    pub fn result(&self, session: &str) -> Option<Result<&T, &str>> {
        match self.checks.get(session) {
            Some(HostKeyCheck::Complete(result)) => Some(result.as_ref().map_err(String::as_str)),
            Some(HostKeyCheck::Pending(_)) | None => None,
        }
    }

    pub fn clear(&mut self) {
        self.checks.clear();
    }
}
