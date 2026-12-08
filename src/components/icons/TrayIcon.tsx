import { AudioLines, Mic, Text } from "lucide-react";

const icons = { idle: Mic, recording: AudioLines, transcribing: Text };

export default function TrayIcon({
  state,
  size,
}: {
  state: keyof typeof icons;
  size: number | string;
}) {
  const Icon = icons[state];
  return <Icon size={size} aria-hidden="true" />;
}
