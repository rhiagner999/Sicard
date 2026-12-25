import { useMemo, useState } from "react";
import { ChannelSidebar } from "./components/ChannelSidebar";
import { ChatPane } from "./components/ChatPane";
import { MemberList } from "./components/MemberList";
import { ServerRail } from "./components/ServerRail";
import { channels, members, messages as seedMessages, servers, voiceChannels } from "./data/mock";
import type { Message } from "./types";

const TOPICS: Record<string, string> = {
  general: "Discussing design system updates and Sicard desktop features",
  "design-feedback": "Screens, tokens and critique",
  engineering: "Client, API and release work",
  announcements: "Product news",
};

export default function App() {
  const [activeServer, setActiveServer] = useState("sicard");
  const [activeChannel, setActiveChannel] = useState("general");
  const [messages, setMessages] = useState<Message[]>(seedMessages);

  const channelName = useMemo(
    () => channels.find((channel) => channel.id === activeChannel)?.name ?? activeChannel,
    [activeChannel],
  );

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

  return (
    <div className="app">
      <ServerRail servers={servers} onSelect={setActiveServer} />
      <ChannelSidebar
        workspace={activeServer === "sicard" ? "Sicard Workspace" : "Sicard Workspace"}
        channels={channels}
        voiceChannels={voiceChannels}
        activeChannel={activeChannel}
        onSelect={setActiveChannel}
      />
      <ChatPane
        channelName={channelName}
        topic={TOPICS[activeChannel] ?? "Channel"}
        messages={messages}
        onSend={send}
      />
      <MemberList members={members} />
    </div>
  );
}
