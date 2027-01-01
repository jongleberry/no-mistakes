const notices = <>
  <ul role="alert">{rows.map(row => row.error && <li className="text-destructive">{row.error}</li>)}</ul>
  <div aria-live="polite">{rows?.flatMap(function (row) { if (row.error) return [<p className="text-destructive">{row.error}</p>] })}</div>
  <div role="alert">{preview || (error && <p className="text-destructive">{error}</p>)}</div>
  <div aria-live="polite">{preview ?? (error ? <p className="text-destructive">{error}</p> : null)}</div>
  <output>{[error && <p className="text-destructive">{error}</p>]}</output>
  <output>{render(error && <p className="text-destructive">{error}</p>)}</output>
  <output>{(prepare(), error && <p className="text-destructive">{error}</p>)}</output>
  <ul>{rows.map(row => row.error && <li className="text-destructive">{row.error}</li>)}</ul>
  {error && <ul>{rows.flatMap(row => [<li className="text-destructive">Failed</li>])}</ul>}
  {preview || <p className="text-destructive">{error}</p>}
  {preview ?? <p className="text-destructive">{message}</p>}
  <Panel role="alert" footer={error && <p className="text-destructive">{error}</p>} />
  <output>{({ notice: error && <p className="text-destructive">{error}</p> }).notice}</output>
  <output>{[...rows.map(row => row.error && <p className="text-destructive">{row.error}</p>)]}</output>
  <output>{(() => { if (error) return <p className="text-destructive">{error}</p> })()}</output>
</>
