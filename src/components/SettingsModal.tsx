import React, { useEffect, useState } from "react";
import { X } from "lucide-react";
import { fetchAgyModels } from "../services/tauriBridge";
import { LlmSettings, RiotApiSettings } from "../types/game";

interface SettingsModalProps {
  open: boolean;
  riotSettings: RiotApiSettings;
  llmSettings: LlmSettings;
  onChangeRiot: (next: RiotApiSettings) => void;
  onChangeLlm: (next: LlmSettings) => void;
  onClose: () => void;
}

export const SettingsModal: React.FC<SettingsModalProps> = ({
  open,
  riotSettings,
  llmSettings,
  onChangeRiot,
  onChangeLlm,
  onClose,
}) => {
  const [agyModels, setAgyModels] = useState<string[]>([
    "gemini-4-carbon-low",
    "gemini-4-carbon-medium",
    "gemini-4-neon-low",
    "gemini-4-neon-medium",
    "claude-sonnet-5-5-low",
  ]);

  useEffect(() => {
    if (!open || llmSettings.provider !== "agy") return;
    fetchAgyModels()
      .then((list) => {
        if (list.length > 0) setAgyModels(list);
      })
      .catch(() => {});
  }, [open, llmSettings.provider]);

  if (!open) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-xs">
      <div className="max-h-[90vh] w-full max-w-md overflow-y-auto rounded-2xl border border-zinc-800 bg-zinc-900 p-5 shadow-2xl">
        <div className="mb-4 flex items-center justify-between">
          <h2 className="text-sm font-bold text-zinc-100">Riot LoL API & LLM Ayarları</h2>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Riot Developer API Section */}
        <div className="mb-5 space-y-3 border-b border-zinc-800 pb-4 text-xs">
          <div className="font-semibold tracking-wider text-amber-400 uppercase">
            Resmi Riot LoL API (Account-V1 / League-V4 / Match-V5)
          </div>

          <div>
            <label className="mb-1 block text-zinc-400">Sunucu Bölgesi</label>
            <select
              value={riotSettings.platform}
              onChange={(e) =>
                onChangeRiot({
                  ...riotSettings,
                  platform: e.target.value as RiotApiSettings["platform"],
                })
              }
              className="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 outline-none focus:border-amber-500"
            >
              <option value="TR1">TR1 (Türkiye)</option>
              <option value="EUW1">EUW1 (Batı Avrupa)</option>
              <option value="EUN1">EUN1 (Kuzey/Doğu Avrupa)</option>
              <option value="NA1">NA1 (Kuzey Amerika)</option>
              <option value="KR">KR (Kore)</option>
            </select>
          </div>

          <div>
            <label className="mb-1 block text-zinc-400">
              Riot Developer API Anahtarı (RGAPI-..., yalnızca yerel cihazda saklanır)
            </label>
            <input
              type="password"
              value={riotSettings.apiKey}
              onChange={(e) => onChangeRiot({ ...riotSettings, apiKey: e.target.value })}
              placeholder="RGAPI-xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"
              className="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 outline-none focus:border-amber-500"
            />
          </div>
        </div>

        {/* Optional LLM Section */}
        <div className="space-y-3 text-xs">
          <div className="font-semibold tracking-wider text-zinc-300 uppercase">
            Opsiyonel AI Taktik Yorumu
          </div>

          <label className="flex items-center justify-between rounded-lg border border-zinc-800 bg-zinc-950/60 px-3 py-2.5">
            <span className="font-medium text-zinc-200">LLM Strateji Yorumu Aktif</span>
            <input
              type="checkbox"
              checked={llmSettings.enabled}
              onChange={(e) => onChangeLlm({ ...llmSettings, enabled: e.target.checked })}
              className="h-4 w-4 accent-amber-500"
            />
          </label>

          <div>
            <label className="mb-1 block text-zinc-400">Sağlayıcı</label>
            <select
              value={llmSettings.provider}
              onChange={(e) => {
                const provider = e.target.value as LlmSettings["provider"];
                const defaultModel =
                  provider === "agy"
                    ? "gemini-4-carbon-low"
                    : provider === "gemini"
                      ? "gemini-2.5-flash"
                      : provider === "ollama"
                        ? "llama3.1"
                        : "gpt-4o-mini";
                onChangeLlm({
                  ...llmSettings,
                  provider,
                  model: defaultModel,
                });
              }}
              className="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 outline-none focus:border-amber-500"
            >
              <option value="agy">AGY Bridge (Yerel agy CLI — API anahtarsız)</option>
              <option value="gemini">Google Gemini API</option>
              <option value="openai">OpenAI / OpenRouter Uyumlu</option>
              <option value="ollama">Yerel Ollama (API anahtarsız)</option>
            </select>
          </div>

          <div>
            <label className="mb-1 block text-zinc-400">Model</label>
            {llmSettings.provider === "agy" ? (
              <select
                value={llmSettings.model}
                onChange={(e) => onChangeLlm({ ...llmSettings, model: e.target.value })}
                className="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 outline-none focus:border-amber-500"
              >
                {agyModels.map((m) => (
                  <option key={m} value={m}>
                    {m}
                  </option>
                ))}
              </select>
            ) : (
              <input
                type="text"
                value={llmSettings.model}
                onChange={(e) => onChangeLlm({ ...llmSettings, model: e.target.value })}
                placeholder={
                  llmSettings.provider === "gemini"
                    ? "gemini-2.5-flash"
                    : llmSettings.provider === "ollama"
                      ? "llama3.1"
                      : "gpt-4o-mini"
                }
                className="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 outline-none focus:border-amber-500"
              />
            )}
          </div>

          {llmSettings.provider !== "ollama" && llmSettings.provider !== "agy" && (
            <div>
              <label className="mb-1 block text-zinc-400">
                LLM API Anahtarı (Yalnızca yerel cihazda saklanır)
              </label>
              <input
                type="password"
                value={llmSettings.apiKey}
                onChange={(e) => onChangeLlm({ ...llmSettings, apiKey: e.target.value })}
                placeholder="API key..."
                className="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 outline-none focus:border-amber-500"
              />
            </div>
          )}

          {llmSettings.provider !== "gemini" && llmSettings.provider !== "agy" && (
            <div>
              <label className="mb-1 block text-zinc-400">Özel Base URL (Opsiyonel)</label>
              <input
                type="text"
                value={llmSettings.baseUrl}
                onChange={(e) => onChangeLlm({ ...llmSettings, baseUrl: e.target.value })}
                placeholder={
                  llmSettings.provider === "ollama"
                    ? "http://localhost:11434/v1"
                    : "https://api.openai.com/v1"
                }
                className="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 outline-none focus:border-amber-500"
              />
            </div>
          )}
        </div>

        <div className="mt-5 flex justify-end">
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg bg-amber-500 px-4 py-2 text-xs font-bold text-zinc-950 hover:bg-amber-400"
          >
            Kaydet ve Kapat
          </button>
        </div>
      </div>
    </div>
  );
};
