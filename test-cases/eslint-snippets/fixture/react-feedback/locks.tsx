const form = <form onSubmit={save}>
  <input disabled={false} />
  <textarea readOnly={false} />
  <fieldset disabled={false}><input /></fieldset>
  <input disabled={false} readOnly />
  <input readOnly={false} disabled={saving} />
  <fieldset disabled={false} {...props}><input /></fieldset>
  <button disabled={saving}>Save</button>
</form>
