// SPDX-License-Identifier: Apache-2.0
//! The rules that may match an act, and the window a count is read over: the lines that stand in
//! the setting, then each clause of the charter the space's acts put, read from the store by its
//! key, one read for each line admission reads (§6.7). The store keeps no read of the facts whose
//! key starts `clause `, so the rules are those reads, each one indexed lookup.

use kernel::rules::guards::{self, Guard};
use kernel::shape::act::Act;
use kernel::shape::ask::{Answers, kind};
use kernel::shape::ledger::{Measure, Name, Window};
use kernel::shape::rules::{Clause, Scope};
use store::{Anchor, Beside, Ledger};

use super::as_clause;
use crate::converse::{Asking, Halt};
use crate::machine::{self, Machine};
use crate::spell;

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Answers the rules that may match an act in a scope, as [`Machine::clauses`] gives them.
    pub(super) async fn rules(
        &self,
        asking: &mut Asking<'_>,
        key: &(Scope, Act),
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let clauses = self.clauses(asking, &key.0).await?;
        known.put::<kind::Rules>(key.clone(), clauses);
        Ok(())
    }

    /// The clauses in force in `scope`: the lines that stand in the setting, then the clause the
    /// store holds for each line admission reads, an owner's line, which replaces the setting's
    /// for its guard (`guards::line`). A scope other than the space's has the setting's lines
    /// alone: no act puts a clause there. The store's clauses are read once a conversation and
    /// kept in `asking`, so that the rules and each count's window read them once.
    ///
    /// # Errors
    ///
    /// As a read of a fact by its id.
    pub(crate) async fn clauses(
        &self,
        asking: &mut Asking<'_>,
        scope: &Scope,
    ) -> Result<Vec<Clause>, Halt> {
        let mut clauses = self.setting.clauses();
        if *scope != Scope::Space(self.setting.space.clone()) {
            return Ok(clauses);
        }
        if let Some(charter) = &asking.charter {
            clauses.extend(charter.iter().cloned());
            return Ok(clauses);
        }
        let mut charter = Vec::new();
        for guard in guards::read() {
            let id = spell::clause(scope, &Name(guard.name().into()))
                .map_err(|refused| Halt::fault(refused.0.to_owned()))?;
            if let Some(clause) = self.fact(asking, &id).await?.and_then(as_clause) {
                charter.push(clause);
            }
        }
        clauses.extend(charter.iter().cloned());
        asking.charter = Some(charter);
        Ok(clauses)
    }

    /// The window a measure over live facts is read over: that of the repeats guard's line in
    /// force, the owner's or the setting's (`machine::window`); none for any other measure, whose
    /// clauses it reads none of.
    pub(super) async fn window(
        &self,
        asking: &mut Asking<'_>,
        measure: &Measure,
    ) -> Result<Option<Window>, Halt> {
        if Guard::named(&measure.name.0) != Some(Guard::Repeats) {
            return Ok(None);
        }
        let clauses = self
            .clauses(asking, &Scope::Space(self.setting.space.clone()))
            .await?;
        machine::window(&clauses)
            .map_err(|stop| Halt::fault(format!("the line of `repeats`: {stop:?}")))
    }
}
