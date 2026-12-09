// Serves https://zaun.chat/.well-known/zaun-publisher.txt: the key ids of the Zaun project's
// publisher keys, which prove that the official registry's `chat.zaun` namespace belongs to
// the publisher that signs with them. Everything else on the host answers 404.
const PROOF = `# Zaun publisher keys for zaun.chat (the chat.zaun namespace)
DquaRhfIhonUOVXnK1Y2WCuz12m6d9bPe9WbA7va4Gk
tvnjYamqi2Tr-91dmYhWcCvUTVbqLfjlFghyAUqDNOQ
`;

export default {
  async fetch(request) {
    const url = new URL(request.url);
    if (url.pathname === "/.well-known/zaun-publisher.txt" && (request.method === "GET" || request.method === "HEAD")) {
      return new Response(request.method === "HEAD" ? null : PROOF, {
        headers: {
          "content-type": "text/plain; charset=utf-8",
          "cache-control": "public, max-age=300",
          "x-content-type-options": "nosniff",
        },
      });
    }
    return new Response("Not found\n", { status: 404, headers: { "content-type": "text/plain; charset=utf-8" } });
  },
};
