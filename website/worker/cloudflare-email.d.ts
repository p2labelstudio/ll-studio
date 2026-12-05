// The part of Cloudflare's runtime module that worker/notify.ts uses. The website has no
// @cloudflare/workers-types, and Next's type check covers worker/ too.
declare module "cloudflare:email" {
  export class EmailMessage {
    constructor(from: string, to: string, raw: string | ReadableStream);
    readonly from: string;
    readonly to: string;
  }
}
