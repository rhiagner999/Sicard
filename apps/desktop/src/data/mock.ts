import type { Channel, Member, Message, Server } from "../types";

export const servers: Server[] = [
  { id: "sicard", label: "S", active: true, gradient: "linear-gradient(140deg,#5B51D8,#8B5CF6)" },
  { id: "design", label: "DS", unread: true, gradient: "linear-gradient(140deg,#E4568B,#8B5CF6)" },
  { id: "eng", label: "EN", gradient: "linear-gradient(140deg,#2FA8C9,#4C6FFF)" },
  { id: "media", label: "MD", gradient: "linear-gradient(140deg,#F2A33C,#E4568B)" },
  { id: "games", label: "GM", gradient: "linear-gradient(140deg,#4C6FFF,#38C172)" },
  { id: "music", label: "MU", gradient: "linear-gradient(140deg,#8B5CF6,#2FA8C9)" },
];

export const channels: Channel[] = [
  { id: "welcome", name: "welcome-rules", kind: "text" },
  { id: "announcements", name: "announcements", kind: "text" },
  { id: "general", name: "general", kind: "text" },
  { id: "feature-requests", name: "feature-requests", kind: "text" },
  { id: "design-feedback", name: "design-feedback", kind: "text" },
  { id: "engineering", name: "engineering", kind: "text" },
  { id: "off-topic", name: "off-topic", kind: "text", unread: 2 },
];

export const voiceChannels: Channel[] = [
  { id: "lounge", name: "Lounge", kind: "voice" },
  { id: "standup", name: "Standup", kind: "voice" },
  { id: "dev-pair", name: "Dev Pair", kind: "voice" },
];

export const messages: Message[] = [
  {
    id: "m1",
    author: "Sarah Chen",
    role: "admin",
    color: "#8B5CF6",
    time: "10:42",
    content:
      "Hey team! Just pushed the initial design specs for the Sicard desktop app. Let me know what you think of the new indigo and violet theme!",
    attachment: { name: "sicard_design_v2.fig", meta: "8 cards · 97 MB" },
  },
  {
    id: "m2",
    author: "Marcus Vance",
    color: "#4C9FFF",
    time: "10:44",
    content: "Looking incredibly sleek! The subtle depth and corner rounding really pop on dark mode.",
    reactions: [
      { emoji: "👍", count: 6 },
      { emoji: "🔥", count: 4 },
      { emoji: "❤️", count: 3 },
    ],
  },
  {
    id: "m3",
    author: "Elena Rostova",
    color: "#E4568B",
    time: "10:47",
    content: "The spacing and typography are spot on. Really digging the message composer.",
  },
  {
    id: "m4",
    author: "Liam Foster",
    color: "#38C172",
    time: "10:49",
    content: "",
    code: "// sicard theme tokens\nconst primary = '#5B51D8';\nconst accent  = '#8B5CF6';",
  },
];

export const members: Member[] = [
  { id: "u1", name: "Sarah Chen", color: "#8B5CF6", status: "online", tag: "admin" },
  { id: "u2", name: "Marcus Vance", color: "#4C9FFF", status: "online" },
  { id: "u3", name: "Elena Rostova", color: "#E4568B", status: "online" },
  { id: "u4", name: "Liam Foster", color: "#38C172", status: "online" },
  { id: "u5", name: "Chloe Kim", color: "#F2A33C", status: "online" },
  { id: "u6", name: "DevBot", color: "#6C7A93", status: "online", tag: "bot" },
  { id: "u7", name: "Sarah Chen", color: "#8B5CF6", status: "offline" },
  { id: "u8", name: "Cather Kanda", color: "#4C9FFF", status: "offline" },
  { id: "u9", name: "Lucy Richard", color: "#E4568B", status: "offline" },
  { id: "u10", name: "Davis Caysen", color: "#38C172", status: "offline" },
  { id: "u11", name: "Josem Brown", color: "#F2A33C", status: "offline" },
  { id: "u12", name: "Ray Boston", color: "#8B5CF6", status: "offline" },
];
