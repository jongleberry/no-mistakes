<?php
namespace App\Jobs;
use App\Mail\SendMail as MailJob;
use App\Ledger as Ledger;
MailJob::dispatch();
SendMail::dispatch();
Ledger\Refresh::dispatch();
\GlobalJob::dispatch();
