/* eslint-disable */
/**
 * Generated `api` utility.
 *
 * THIS CODE IS AUTOMATICALLY GENERATED.
 *
 * To regenerate, run `npx convex dev`.
 * @module
 */

import type * as accounts from "../accounts.js";
import type * as admin from "../admin.js";
import type * as auth from "../auth.js";
import type * as crons from "../crons.js";
import type * as email from "../email.js";
import type * as emailConfig from "../emailConfig.js";
import type * as ext from "../ext.js";
import type * as fonts from "../fonts.js";
import type * as http from "../http.js";
import type * as lib from "../lib.js";
import type * as library from "../library.js";
import type * as orgs from "../orgs.js";
import type * as plan from "../plan.js";
import type * as plans from "../plans.js";
import type * as relay from "../relay.js";
import type * as releases from "../releases.js";
import type * as sync from "../sync.js";
import type * as team from "../team.js";
import type * as workspace from "../workspace.js";

import type {
  ApiFromModules,
  FilterApi,
  FunctionReference,
} from "convex/server";

declare const fullApi: ApiFromModules<{
  accounts: typeof accounts;
  admin: typeof admin;
  auth: typeof auth;
  crons: typeof crons;
  email: typeof email;
  emailConfig: typeof emailConfig;
  ext: typeof ext;
  fonts: typeof fonts;
  http: typeof http;
  lib: typeof lib;
  library: typeof library;
  orgs: typeof orgs;
  plan: typeof plan;
  plans: typeof plans;
  relay: typeof relay;
  releases: typeof releases;
  sync: typeof sync;
  team: typeof team;
  workspace: typeof workspace;
}>;

/**
 * A utility for referencing Convex functions in your app's public API.
 *
 * Usage:
 * ```js
 * const myFunctionReference = api.myModule.myFunction;
 * ```
 */
export declare const api: FilterApi<
  typeof fullApi,
  FunctionReference<any, "public">
>;

/**
 * A utility for referencing Convex functions in your app's internal API.
 *
 * Usage:
 * ```js
 * const myFunctionReference = internal.myModule.myFunction;
 * ```
 */
export declare const internal: FilterApi<
  typeof fullApi,
  FunctionReference<any, "internal">
>;

export declare const components: {};
