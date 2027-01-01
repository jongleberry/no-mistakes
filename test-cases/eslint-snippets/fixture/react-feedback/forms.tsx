const forms = <>
  <form onSubmit={save}>
    <Input value={v} />
    <fieldset><Input /></fieldset>
    <fieldset disabled={busy}><Input /></fieldset><Switch />
    <input type="checkbox" readOnly={busy} />
    <input type="text" readOnly={busy} />
    <ProfileFields />
    <input type="hidden" /><input type={'hidden'} />
    <input disabled={busy} /><textarea readOnly />
    <Input {...props} /><fieldset {...props}><Switch /></fieldset>
    <input type={kind} />
    <input type="radio" readOnly /><input type="file" readOnly />
    <select readOnly />
    {visible && (ready ? (<Button loading={flag} /> as JSX.Element) : null)}
  </form>
  <form onSubmit={save}><Input /><Button /></form>
  <form onSubmit={save}><input /><button disabled={!isValid} /></form>
  <form onSubmit={save}><input /><button disabled={checkSavings || isLoadingsValid} /></form>
  <fieldset disabled><form onSubmit={save}><Input /><Button loading /></form></fieldset>
  <form><input /><button disabled={busy} /></form>
  <form onSubmit={save}><textarea /><button disabled={!isValid || mutation.isPending} /></form>
  <form onSubmit={save}><input /><button disabled={isPosting} /></form>
  <form onSubmit={save}><input type="submit" disabled={isSaving} /><input /></form>
  <form onSubmit={save}><button disabled={isSubmitting()} />{show && <><select /></>}</form>
  <form onSubmit={save}><input /><button disabled={state?.loading} /></form>
  <form onSubmit={save}><input /><button disabled={busy} /></form>
  <form onSubmit={save}><input /><button disabled={isSaving} /></form>
</>
const extras = <>
  <form onSubmit={save}><UI.Input /><fieldset disabled><UI.Button loading /></fieldset></form>
  <form onSubmit={save}><textarea /><button disabled={enabled ? check(isSaving) : false} /></form>
  <form onSubmit={save}><input /><button disabled={check(false) ? locked : isBusy} /></form>
  <form onSubmit={save}><input /><button disabled={(!isPending as boolean)} /></form>
  <form onSubmit={save}><input /><button disabled={busy === true} /></form>
  <form onSubmit={save}><input /><button disabled={flag ? locked : invalid} /></form>
  <form onSubmit={save}><input type="reset" /><button disabled={busy} /></form>
  <form onSubmit={save}><fieldset {...props}><input /></fieldset><button disabled={busy} /></form>
  <form onSubmit={save}><Slot render={() => <input />} /><button disabled={busy} /></form>
  <form onSubmit={save}><input /><button disabled={validate("saving")} /></form>
  <form onSubmit={save}>
    {/* no-mistakes-disable-next-line react-form-locks-fields-while-saving -- keeps unsent text */}
    <textarea />
    <button disabled={busy} />
  </form>
</>
