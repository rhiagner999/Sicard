import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ChannelSidebar } from "./components/ChannelSidebar";
import { ChatPane } from "./components/ChatPane";
import { DmSidebar } from "./components/DmSidebar";
import { MemberList } from "./components/MemberList";
import { ServerRail } from "./components/ServerRail";
import type { CustomEmoji } from "./components/EmojiPicker";
import { NotificationPopover, type NotificationItem } from "./components/NotificationPopover";
import { ThemeMenu, type Theme } from "./components/ThemeMenu";
import { SearchPanel, type SearchHit } from "./components/SearchPanel";
import { ThreadPanel } from "./components/ThreadPanel";
import { VoiceStage } from "./components/VoiceStage";
import { channels, members, messages as seedMessages, servers, voiceChannels } from "./data/mock";
import { api } from "./lib/api";
import {
  connectVoice,
  disconnectVoice,
  onRosterChange,
  setMicrophone,
  type VoiceParticipant,
  type VoiceStatus,
} from "./lib/voice";
import type { Message } from "./types";
import type { Room } from "livekit-client";

const TOPICS: Record<string, string> = {
  general: "Discussing design system updates and Sicard desktop features",
  "design-feedback": "Screens, tokens and critique",
  engineering: "Client, API and release work",
  announcements: "Product news",
};

type View = "guild" | "dm";

/** Deep links: ?view=dm opens direct messages, ?voice=<channel id> opens a voice channel. */
function initialView(): View {
  if (typeof window === "undefined") return "guild";
  return new URLSearchParams(window.location.search).get("view") === "dm" ? "dm" : "guild";
}

function initialVoiceChannel(): string | null {
  if (typeof window === "undefined") return null;
  return new URLSearchParams(window.location.search).get("voice");
}

export default function App() {
  const [view, setView] = useState<View>(initialView);
  const [activeChannel, setActiveChannel] = useState("general");
  const [activeDm, setActiveDm] = useState<string | null>(members[0]?.id ?? null);
  const [messages, setMessages] = useState<Message[]>(seedMessages);
  const [openThread, setOpenThread] = useState<Message | null>(() => {
    if (typeof window === "undefined") return null;
    const id = new URLSearchParams(window.location.search).get("thread");
    return id ? seedMessages.find((message) => message.id === id) ?? null : null;
  });
  const [threadReplies, setThreadReplies] = useState<Record<string, Message[]>>({
    m1: [
      {
        id: "t1",
        author: "Elena Rostova",
        color: "#E4568B",
        time: "10:52",
        content: "Love the token hierarchy here. Can we double-check the focus ring contrast for violet-600?",
      },
      {
        id: "t2",
        author: "Marcus Vance",
        color: "#4C9FFF",
        time: "10:55",
        content: "Agreed, the focus ring might need violet-700 to meet AA guidelines.",
      },
    ],
  });

  const [voiceChannel, setVoiceChannel] = useState<string | null>(initialVoiceChannel);
  const [searchQuery, setSearchQuery] = useState(() =>
    typeof window === "undefined" ? "" : new URLSearchParams(window.location.search).get("search") ?? "",
  );
  const [searchOpen, setSearchOpen] = useState(() => {
    if (typeof window === "undefined") return false;
    return new URLSearchParams(window.location.search).has("search");
  });
  const [theme, setTheme] = useState<Theme>(() => {
    if (typeof window === "undefined") return "midnight";
    return (window.localStorage.getItem("sicard-theme") as Theme | null) ?? "midnight";
  });
  const [themeMenuOpen, setThemeMenuOpen] = useState(() => {
    if (typeof window === "undefined") return false;
    return new URLSearchParams(window.location.search).get("theme") === "1";
  });
  const [emojis] = useState<CustomEmoji[]>([
    { id: "e1", name: "party_parrot", imageUrl: "https://api.dicebear.com/9.x/shapes/svg?seed=parrot" },
    { id: "e2", name: "ship_it", imageUrl: "https://api.dicebear.com/9.x/shapes/svg?seed=ship" },
    { id: "e3", name: "lgtm", imageUrl: "https://api.dicebear.com/9.x/shapes/svg?seed=lgtm" },
  ]);
  const [stickers] = useState<CustomEmoji[]>([
    { id: "s1", name: "deploy", imageUrl: "https://api.dicebear.com/9.x/shapes/svg?seed=deploy" },
    { id: "s2", name: "nice", imageUrl: "https://api.dicebear.com/9.x/shapes/svg?seed=nice" },
  ]);
  const [notificationsOpen, setNotificationsOpen] = useState(() => {
    if (typeof window === "undefined") return false;
    return new URLSearchParams(window.location.search).get("notifications") === "1";
  });
  const [notifications, setNotifications] = useState<NotificationItem[]>([
    {
      id: "n1",
      kind: "mention",
      title: "Marcus Vance mentioned you",
      body: "“@alex_dev can you check the focus ring on the new buttons?”",
      time: "10:58",
      read: false,
    },
    {
      id: "n2",
      kind: "dm",
      title: "Sarah Chen",
      body: "Sent you the updated tokens file",
      time: "10:41",
      read: false,
    },
    {
      id: "n3",
      kind: "friend_request",
      title: "Chloe Kim",
      body: "wants to be your friend",
      time: "09:12",
      read: true,
    },
  ]);
  const [voiceStatus, setVoiceStatus] = useState<VoiceStatus>("idle");
  const [voiceError, setVoiceError] = useState<string | null>(null);
  const [voiceParticipants, setVoiceParticipants] = useState<VoiceParticipant[]>([]);
  const [muted, setMuted] = useState(false);
  const [deafened, setDeafened] = useState(false);
  const roomRef = useRef<Room | null>(null);
  const unsubscribeRef = useRef<(() => void) | null>(null);

  const unreadNotifications = notifications.filter((item) => !item.read).length;

  const channelName = useMemo(
    () => channels.find((channel) => channel.id === activeChannel)?.name ?? activeChannel,
    [activeChannel],
  );

  const searchResults: SearchHit[] = useMemo(() => {
    const query = searchQuery.trim().toLowerCase();
    if (!query) return [];
    return messages
      .filter((message) => message.content.toLowerCase().includes(query))
      .map((message) => ({ channel: channelName, message }));
  }, [channelName, messages, searchQuery]);

  const voiceChannelName = useMemo(
    () => voiceChannels.find((channel) => channel.id === voiceChannel)?.name ?? "Voice",
    [voiceChannel],
  );

  const dmPartner = useMemo(
    () => members.find((member) => member.id === activeDm) ?? null,
    [activeDm],
  );

  const stopVoice = useCallback(async () => {
    unsubscribeRef.current?.();
    unsubscribeRef.current = null;
    if (roomRef.current) {
      await disconnectVoice(roomRef.current);
      roomRef.current = null;
    }
    setVoiceParticipants([]);
    setVoiceStatus("idle");
  }, []);

  const joinVoice = useCallback(async () => {
    if (!voiceChannel) return;
    setVoiceStatus("connecting");
    setVoiceError(null);
    try {
      const session = await connectVoice(voiceChannel);
      roomRef.current = session.room;
      unsubscribeRef.current = onRosterChange(session.room, setVoiceParticipants);
      setVoiceParticipants(
        session.room.localParticipant
          ? [{ id: session.room.localParticipant.identity, name: "alex_dev", muted: false, speaking: false, local: true }]
          : [],
      );
      setVoiceStatus("connected");
    } catch (error) {
      setVoiceStatus("error");
      setVoiceError(error instanceof Error ? error.message : "could not reach the voice server");
    }
  }, [voiceChannel]);

  const leaveVoice = useCallback(async () => {
    const channel = voiceChannel;
    await stopVoice();
    if (channel) {
      try {
        await api.voiceLeave(channel);
      } catch {
        // leaving is best-effort; the server clears presence on its own timeout
      }
    }
    setVoiceChannel(null);
  }, [stopVoice, voiceChannel]);

  async function toggleMute() {
    const room = roomRef.current;
    const next = !muted;
    setMuted(next);
    if (room) {
      try {
        await setMicrophone(room, !next);
      } catch {
        // microphone permission can be denied; keep the UI state honest
        setMuted(!next);
      }
    }
  }

  function toggleDeafen() {
    setDeafened((current) => !current);
  }

  useEffect(() => () => void stopVoice(), [stopVoice]);

  function send(content: string) {
    setMessages((current) => [
      ...current,
      {
        id: `local-${current.length + 1}`,
        author: "alex_dev",
        color: "#2FA8C9",
        time: new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }),
        content,
      },
    ]);
  }

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    window.localStorage.setItem("sicard-theme", theme);
  }, [theme]);

  return (
    <div className={`app${openThread ? " app--thread" : ""}`}>
      <ServerRail
        servers={servers}
        onSelect={() => {
          setView("guild");
          setVoiceChannel(null);
        }}
        onOpenDms={() => setView("dm")}
        dmsActive={view === "dm"}
        onOpenSettings={() => setThemeMenuOpen((open) => !open)}
      />
      {view === "guild" ? (
        <ChannelSidebar
          workspace="Sicard Workspace"
          channels={channels}
          voiceChannels={voiceChannels}
          activeChannel={voiceChannel ? "" : activeChannel}
          activeVoiceChannel={voiceChannel}
          onSelect={(id) => {
            setVoiceChannel(null);
            setActiveChannel(id);
          }}
          onSelectVoice={(id) => {
            setVoiceChannel(id);
            setVoiceStatus("idle");
            setVoiceParticipants([]);
          }}
        />
      ) : (
        <DmSidebar friends={members.filter((member) => member.status === "online")} activeDm={activeDm} onSelect={setActiveDm} />
      )}
      {searchOpen ? (
        <SearchPanel
          query={searchQuery}
          results={searchResults}
          onQueryChange={setSearchQuery}
          onClose={() => {
            setSearchOpen(false);
            setSearchQuery("");
          }}
        />
      ) : voiceChannel ? (
        <VoiceStage
          channelName={voiceChannelName}
          status={voiceStatus}
          participants={voiceParticipants}
          muted={muted}
          deafened={deafened}
          error={voiceError}
          onJoin={joinVoice}
          onLeave={leaveVoice}
          onToggleMute={toggleMute}
          onToggleDeafen={toggleDeafen}
        />
      ) : view === "dm" ? (
        <ChatPane
          channelName={dmPartner ? dmPartner.name : "Direct message"}
          topic="Direct message"
          messages={messages.slice(-3)}
          onSend={send}
          direct
        />
      ) : (
        <ChatPane
          channelName={channelName}
          topic={TOPICS[activeChannel] ?? "Channel"}
          messages={messages}
          onSend={send}
          onOpenThread={setOpenThread}
          onSearch={(query) => {
            setSearchQuery(query);
            setSearchOpen(true);
          }}
          onOpenNotifications={() => setNotificationsOpen((open) => !open)}
          unreadNotifications={unreadNotifications}
          emojis={emojis}
          stickers={stickers}
        />
      )}
      {themeMenuOpen ? (
        <ThemeMenu
          theme={theme}
          onChange={(next) => {
            setTheme(next);
            setThemeMenuOpen(false);
          }}
          onClose={() => setThemeMenuOpen(false)}
        />
      ) : null}
      {notificationsOpen ? (
        <NotificationPopover
          items={notifications}
          onClose={() => setNotificationsOpen(false)}
          onMarkAllRead={() => setNotifications((current) => current.map((item) => ({ ...item, read: true })))}
        />
      ) : null}
      {openThread ? (
        <ThreadPanel
          parent={openThread}
          replies={threadReplies[openThread.id] ?? []}
          onClose={() => setOpenThread(null)}
          onReply={(content) =>
            setThreadReplies((current) => ({
              ...current,
              [openThread.id]: [
                ...(current[openThread.id] ?? []),
                {
                  id: `r-${Date.now()}`,
                  author: "alex_dev",
                  color: "#2FA8C9",
                  time: new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }),
                  content,
                },
              ],
            }))
          }
        />
      ) : null}
      <MemberList members={members} />
    </div>
  );
}
