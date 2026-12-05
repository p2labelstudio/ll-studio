import { cronJobs } from "convex/server";
import { internal } from "./_generated/api";

const crons = cronJobs();
crons.daily("prune expired invitations, codes and old jobs", { hourUTC: 3, minuteUTC: 17 }, internal.admin.prune, {});
export default crons;
