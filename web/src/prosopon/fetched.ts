// A file the application serves. A server that answers with a refusal has not served it.

export const fetched = async (url: URL): Promise<Response> => {
  const response = await fetch(url)
  if (!response.ok) throw new Error(`${url.pathname}: ${response.status} ${response.statusText}`)
  return response
}
export default fetched
