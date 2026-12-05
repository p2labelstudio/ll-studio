// Whether the server can send email (see email.ts). Read by the apps through plan:status
// so they offer "Forgot password" only when a reset code can actually be sent.
export function emailConfigured(): boolean {
  return !!(process.env.SMTP_URL || process.env.RESEND_API_KEY) && !!process.env.EMAIL_FROM;
}
