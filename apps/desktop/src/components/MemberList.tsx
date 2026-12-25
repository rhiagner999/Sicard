import type { Member } from "../types";

interface Props {
  members: Member[];
}

function Row({ member }: { member: Member }) {
  return (
    <li className={`member${member.status === "offline" ? " member--offline" : ""}`}>
      <span className="avatar avatar--xs" style={{ background: member.color }}>
        {member.name.slice(0, 1)}
        <i className={`dot dot--${member.status}`} />
      </span>
      <span className="member__name">{member.name}</span>
      {member.tag ? <span className={`badge badge--${member.tag}`}>{member.tag}</span> : null}
    </li>
  );
}

export function MemberList({ members }: Props) {
  const online = members.filter((member) => member.status === "online");
  const offline = members.filter((member) => member.status === "offline");

  return (
    <aside className="members">
      <h2 className="members__title">MEMBERS — {members.length + 30}</h2>
      <p className="members__group">ONLINE — {online.length + 8}</p>
      <ul className="members__list">
        {online.map((member) => (
          <Row key={member.id} member={member} />
        ))}
      </ul>
      <p className="members__group">OFFLINE — {offline.length + 16}</p>
      <ul className="members__list">
        {offline.map((member) => (
          <Row key={member.id} member={member} />
        ))}
      </ul>
    </aside>
  );
}
