use super::{BlockOutcome, NavFrame, NavPass, PathCounts, Statement};

impl<'a> NavPass<'a, '_, '_> {
    pub(super) fn eval_try(
        &mut self,
        frame: &NavFrame<'a>,
        block: &[Statement],
        handler: Option<&[Statement]>,
        finalizer: Option<&[Statement]>,
    ) -> Result<BlockOutcome<'a>, (u32, &'static str)> {
        let start = self.progress.prefix;
        let tc = if let Some(handler) = handler {
            let try_o = self.run_block(&mut frame.may_not_run(), block)?;
            let try_max = try_o.counts.max_any();
            self.progress.prefix = start.add(try_max);
            let catch_o = self.run_block(&mut frame.may_not_run(), handler)?;
            let shifted = BlockOutcome {
                counts: PathCounts {
                    continuing: catch_o.counts.continuing.map(|c| try_max.add(c)),
                    returned: catch_o.counts.returned.map(|r| try_max.add(r)),
                },
                returned_value: catch_o.returned_value,
            };
            try_o.join(shifted)
        } else {
            self.run_block(&mut frame.clone(), block)?
        };
        let Some(finalizer) = finalizer else {
            return Ok(tc);
        };
        self.progress.prefix = start.add(tc.counts.max_any());
        let fin_o = self.run_block(&mut frame.clone(), finalizer)?;
        Ok(tc.with_finally(fin_o))
    }
}
