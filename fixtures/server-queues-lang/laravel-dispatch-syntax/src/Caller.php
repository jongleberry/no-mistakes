<?php
namespace Demo\Jobs;

class ParentJob {}

class Caller extends ParentJob
{
    public function run($job)
    {
        UpperJob::Dispatch();
        SpacedJob :: dispatch();
        $note = 'QuotedJob::dispatch()';
        parent::dispatch();
        $job::dispatch();
    }
}
