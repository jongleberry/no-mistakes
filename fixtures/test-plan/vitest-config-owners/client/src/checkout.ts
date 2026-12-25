export async function pay(euros: number) {
  const body = JSON.stringify({ cents: euros * 100 })
  const response = await fetch('https://payments.example/charges', { method: 'POST', body })
  return (await response.json()).state
}
