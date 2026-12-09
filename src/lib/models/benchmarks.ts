import { languageIdentity } from "@handy-computer/models";
import data from "./benchmark-results.json";

export interface BenchmarkResult {
  language: string;
  condition: string;
  device: number;
  backend: string;
  mode: string;
  clips: number;
  seconds: number;
  words: number;
  errors: number;
  loadMs: number;
  firstMs?: number | null;
  warmMs?: number | null;
  speed?: number | null;
  previewErrors?: number;
  previewClips?: number;
  finalizedClips?: number;
  firstPreviewMs?: number | null;
  afterStopMs?: number | null;
}

export const benchmarkModels = {
  parakeet: {
    id: "handy-computer/parakeet-tdt-0.6b-v2-gguf/parakeet-tdt-0.6b-v2-Q8_0.gguf",
    name: "Parakeet TDT 0.6B v2 · Q8_0",
  },
  flex: {
    id: "paribompally/indic-transcribe-flex-gguf/indic-transcribe-flex-Q8_0.gguf",
    name: "Indic-Transcribe Flex · Q8_0",
  },
  nemotron: {
    id: "handy-computer/nemotron-3.5-asr-streaming-0.6b-gguf/nemotron-3.5-asr-streaming-0.6b-Q8_0.gguf",
    name: "Nemotron Streaming 3.5 0.6B · Q8_0",
  },
  pair: {
    id: "pair",
    name: "Parakeet v2 + Indic-Transcribe Flex · Q8_0",
  },
  qwen: {
    id: "handy-computer/Qwen3-ASR-0.6B-gguf/Qwen3-ASR-0.6B-Q8_0.gguf",
    name: "Qwen3-ASR 0.6B · Q8_0",
  },
} as const;

export type BenchmarkModel = keyof typeof benchmarkModels;
export const benchmarkResults: Partial<
  Record<BenchmarkModel, BenchmarkResult[]>
> = data;
const byId = new Map<string, BenchmarkModel>(
  (Object.keys(benchmarkModels) as BenchmarkModel[]).map((key) => [
    benchmarkModels[key].id,
    key,
  ]),
);

export const errorPercent = (words: number, errors: number) =>
  (100 * errors) / words;

export function localBatchResult(id: string, language: string) {
  const key = byId.get(id);
  const results = key ? benchmarkResults[key] : undefined;
  const canonical = languageIdentity(language);
  return results?.find(
    (result) =>
      result.language === canonical &&
      result.mode === "batch" &&
      result.condition === "clean" &&
      result.device === 0,
  );
}
