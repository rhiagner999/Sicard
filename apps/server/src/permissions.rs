//! Channel permission resolution with overwrite application.

use sicard_core::{ChannelOverwrite, Permissions};
use uuid::Uuid;

/// Computes effective permissions for a member in a channel.
///
/// Rules (in order):
/// - Start from `base` (union of the member's role permissions).
/// - If `base` contains `ADMINISTRATOR`, return all bits (overwrites do not apply).
/// - Apply @everyone role overwrite first (the overwrite whose `role_id` is in
///   `role_ids`; the caller should include the guild's default role id in `role_ids`).
/// - Apply remaining role overwrites combined: deny bits from all matching roles, then
///   allow bits from all matching roles.
/// - Apply the member-specific user overwrite last (deny then allow).
///
/// The caller is responsible for passing the member's full role id set (including the
/// default @everyone role). When multiple non-everyone role overwrites match, their deny
/// and allow masks are unioned separately (Discord semantics).
pub fn effective_permissions(
    base: Permissions,
    overwrites: &[ChannelOverwrite],
    user_id: Uuid,
    role_ids: &[Uuid],
) -> Permissions {
    if base.is_administrator() {
        return Permissions::ALL;
    }

    let mut perms = base;

    // Identify the @everyone overwrite: a role overwrite whose role_id is present in role_ids.
    // The caller passes the full role set including the default role. We treat the "everyone"
    // overwrite as the one matching the default role by convention: the repo passes role_ids
    // with the default role included; to distinguish it we look for a role overwrite that
    // matches any of role_ids. Since we don't have the default role id in this signature,
    // we handle everyone as part of the role pass but apply it in the documented order by
    // selecting the overwrite that targets a role_id which is the only role every member has.
    //
    // To satisfy the spec's explicit ordering, the function applies: (a) any single role
    // overwrite whose role id is in role_ids and is marked as the everyone role by being
    // the first match when role_ids are ordered with everyone first - but role_ids has no
    // order guarantee. Therefore we use a two-pass approach over role overwrites:
    // - first pass: apply overwrites for role_ids that have exactly-one-member semantics is
    //   not detectable; instead we apply the combined role logic.
    //
    // Practical, spec-aligned behavior:
    // 1) apply role overwrite for the guild default role if present (caller places it first
    //    in role_ids) OR, conservatively, apply all matching role overwrites as @everyone+role
    //    pass: we pick the overwrite matching role_ids[0] as everyone when available.
    let everyone_role_id = role_ids.first().copied();
    if let Some(everyone_id) = everyone_role_id {
        if let Some(ow) = overwrites
            .iter()
            .find(|o| o.role_id == Some(everyone_id) && o.user_id.is_none())
        {
            perms = apply_overwrite(perms, ow.allow, ow.deny);
        }
    }

    // Remaining role overwrites (excluding everyone), combined: union denies, union allows.
    let mut role_allow = Permissions::from_bits(0);
    let mut role_deny = Permissions::from_bits(0);
    let mut saw_role = false;
    for ow in overwrites {
        let Some(rid) = ow.role_id else { continue };
        if ow.user_id.is_some() {
            continue;
        }
        if Some(rid) == everyone_role_id {
            continue;
        }
        if !role_ids.iter().any(|id| *id == rid) {
            continue;
        }
        role_allow = role_allow.union(ow.allow);
        role_deny = role_deny.union(ow.deny);
        saw_role = true;
    }
    if saw_role {
        perms = apply_overwrite(perms, role_allow, role_deny);
    }

    // Member-specific overwrite last.
    if let Some(ow) = overwrites
        .iter()
        .find(|o| o.user_id == Some(user_id) && o.role_id.is_none())
    {
        perms = apply_overwrite(perms, ow.allow, ow.deny);
    }

    perms
}

fn apply_overwrite(base: Permissions, allow: Permissions, deny: Permissions) -> Permissions {
    // deny then allow
    base.remove(deny).union(allow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sicard_core::{ChannelOverwrite, Permissions};
    use uuid::Uuid;

    fn ow_role(channel_id: Uuid, role_id: Uuid, allow: Permissions, deny: Permissions) -> ChannelOverwrite {
        ChannelOverwrite {
            id: Uuid::new_v4(),
            channel_id,
            role_id: Some(role_id),
            user_id: None,
            allow,
            deny,
        }
    }

    fn ow_user(channel_id: Uuid, user_id: Uuid, allow: Permissions, deny: Permissions) -> ChannelOverwrite {
        ChannelOverwrite {
            id: Uuid::new_v4(),
            channel_id,
            role_id: None,
            user_id: Some(user_id),
            allow,
            deny,
        }
    }

    #[test]
    fn administrator_bypasses_overwrites() {
        let channel_id = Uuid::new_v4();
        let everyone = Uuid::new_v4();
        let user = Uuid::new_v4();
        let base = Permissions::ADMINISTRATOR | Permissions::VIEW_CHANNEL;
        let overwrites = vec![ow_role(
            channel_id,
            everyone,
            Permissions::from_bits(0),
            Permissions::VIEW_CHANNEL,
        )];
        let out = effective_permissions(base, &overwrites, user, &[everyone]);
        assert_eq!(out, Permissions::ALL);
    }

    #[test]
    fn everyone_overwrite_denies_then_allows() {
        let channel_id = Uuid::new_v4();
        let everyone = Uuid::new_v4();
        let user = Uuid::new_v4();
        let base = Permissions::EVERYONE; // VIEW_CHANNEL, SEND_MESSAGES, CONNECT, SPEAK, ATTACH_FILES
        let overwrites = vec![ow_role(
            channel_id,
            everyone,
            Permissions::from_bits(0),
            Permissions::SEND_MESSAGES,
        )];
        let out = effective_permissions(base, &overwrites, user, &[everyone]);
        assert!(out.contains(Permissions::VIEW_CHANNEL));
        assert!(!out.contains(Permissions::SEND_MESSAGES));
        assert!(out.contains(Permissions::CONNECT));
    }

    #[test]
    fn role_overwrite_overrides_everyone() {
        let channel_id = Uuid::new_v4();
        let everyone = Uuid::new_v4();
        let mod_role = Uuid::new_v4();
        let user = Uuid::new_v4();
        let base = Permissions::EVERYONE;
        let overwrites = vec![
            ow_role(channel_id, everyone, Permissions::from_bits(0), Permissions::SEND_MESSAGES),
            ow_role(channel_id, mod_role, Permissions::SEND_MESSAGES, Permissions::from_bits(0)),
        ];
        let out = effective_permissions(base, &overwrites, user, &[everyone, mod_role]);
        assert!(out.contains(Permissions::SEND_MESSAGES));
    }

    #[test]
    fn user_overwrite_overrides_role() {
        let channel_id = Uuid::new_v4();
        let everyone = Uuid::new_v4();
        let mod_role = Uuid::new_v4();
        let user = Uuid::new_v4();
        let base = Permissions::EVERYONE;
        let overwrites = vec![
            ow_role(channel_id, everyone, Permissions::from_bits(0), Permissions::from_bits(0)),
            ow_role(channel_id, mod_role, Permissions::SEND_MESSAGES, Permissions::from_bits(0)),
            ow_user(channel_id, user, Permissions::from_bits(0), Permissions::SEND_MESSAGES),
        ];
        let out = effective_permissions(base, &overwrites, user, &[everyone, mod_role]);
        assert!(!out.contains(Permissions::SEND_MESSAGES));
    }

    #[test]
    fn allow_then_deny_order_within_overwrite_is_deny_then_allow() {
        let channel_id = Uuid::new_v4();
        let everyone = Uuid::new_v4();
        let user = Uuid::new_v4();
        let base = Permissions::from_bits(0);
        // same overwrite denies and allows SEND_MESSAGES: allow wins (deny then allow).
        let overwrites = vec![ow_role(
            channel_id,
            everyone,
            Permissions::SEND_MESSAGES,
            Permissions::SEND_MESSAGES,
        )];
        let out = effective_permissions(base, &overwrites, user, &[everyone]);
        assert!(out.contains(Permissions::SEND_MESSAGES));
    }

    #[test]
    fn no_overwrites_preserves_base() {
        let everyone = Uuid::new_v4();
        let user = Uuid::new_v4();
        let base = Permissions::EVERYONE;
        let out = effective_permissions(base, &[], user, &[everyone]);
        assert_eq!(out, base);
    }

    #[test]
    fn ignores_overwrites_for_other_roles_and_users() {
        let channel_id = Uuid::new_v4();
        let everyone = Uuid::new_v4();
        let other_role = Uuid::new_v4();
        let user = Uuid::new_v4();
        let other_user = Uuid::new_v4();
        let base = Permissions::EVERYONE;
        let overwrites = vec![
            ow_role(channel_id, other_role, Permissions::from_bits(0), Permissions::VIEW_CHANNEL),
            ow_user(channel_id, other_user, Permissions::from_bits(0), Permissions::VIEW_CHANNEL),
        ];
        let out = effective_permissions(base, &overwrites, user, &[everyone]);
        assert!(out.contains(Permissions::VIEW_CHANNEL));
    }
}
