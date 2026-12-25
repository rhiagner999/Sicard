export type ChannelKind = "text" | "voice";

export interface Channel {
  id: string;
  name: string;
  kind: ChannelKind;
  unread?: number;
}

export interface Reaction {
  emoji: string;
  count: number;
}

export interface Attachment {
  name: string;
  meta: string;
}

export interface Message {
  id: string;
  author: string;
  authorTag?: string;
  role?: "admin" | "bot";
  color: string;
  time: string;
  content: string;
  code?: string;
  attachment?: Attachment;
  reactions?: Reaction[];
}

export interface Member {
  id: string;
  name: string;
  color: string;
  status: "online" | "offline";
  tag?: "admin" | "bot";
}

export interface Server {
  id: string;
  label: string;
  active?: boolean;
  unread?: boolean;
  gradient: string;
}
