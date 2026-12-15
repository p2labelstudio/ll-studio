import { cronJobs } from "convex/server";
import { internal } from "./_generated/api";

const crons = cronJobs();
crons.daily("prune expired invitations, codes and old jobs", { hourUTC: 3, minuteUTC: 17 }, internal.admin.prune, {});
crons.daily("empty the trash of deleted labels, printers and data files", { hourUTC: 3, minuteUTC: 57 }, internal.workspace.purge, {});
export default crons;
