/**
 * A dependency that must be reachable before the service takes traffic.
 * Register implementations under {@link READINESS_CHECKS} (see KitModule).
 */
export interface ReadinessCheck {
  readonly name: string;
  /** Resolves when healthy; rejects with the reason otherwise. */
  check(): Promise<void>;
}

export const READINESS_CHECKS = Symbol('READINESS_CHECKS');
