<?php
namespace App\Jobs;
use App\Mail\SendMail as MailJob;
use App\Ledger as Ledger;
MailJob::dispatch();
SendMail::dispatch();
Ledger\Refresh::dispatch();
\GlobalJob::dispatch();
use App\Tasks\Record;
use App\Tasks\Record as SaveRecord;
use App\Tasks\{Index, Index as BuildIndex};
Record::dispatch();
SaveRecord::dispatch();
Index::dispatch();
BuildIndex::dispatch();
OuterJob::dispatch(InnerJob::dispatch());
OuterJob::dispatch(\RootJob::dispatch());
