const results = <>
  {error && <p className="text-sm text-destructive">{error}</p>}
  {loadError && <p className="text-destructive">{t('loadFailed')}</p>}
  {error && <p id={errorId} className="text-destructive">{error}</p>}
  {error && <p role="alert" className="text-destructive">{error}</p>}
  {error && <div role="alert"><p className="text-destructive">{error}</p></div>}
  <output className="text-green-700">{successMessage}</output>
  {required && <span className="text-destructive">*</span>}
  {error && <p {...props} className="text-destructive" />}
  {error && <div {...props}><p className="text-destructive" /></div>}
  {error && <Alert><p className="text-destructive" /></Alert>}
  {error && <output><p className="text-destructive" /></output>}
  {error && <p aria-live="polite" className="text-destructive" />}
  {problem && <p className="text-destructive">{problem}</p>}
  {error && <p className={classes}>{error}</p>}
  {error && <p className="text-destructive-more" />}
  <p className="text-destructive">{error}</p>
  {ready ? (<><p className={'text-green-700'}>{state.successMessage}</p></> as JSX.Element) : null}
  {error && <>{ready && <p className="text-destructive">Failed</p>}</>}
</>
function Result() {
  if (loadError) return <><p className="text-destructive">Failed</p></>
}
function More() {
  if (visible) {
    if (ready) return <p className="text-destructive">{message}</p>
  }
  // no-mistakes-disable-next-line react-result-message-needs-live-region -- present in initial HTML
  return error && <p className="text-destructive">{error}</p>
}
