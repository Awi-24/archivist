import { useEffect, useRef, useState } from "react";
import { Loader2, RefreshCw } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { useT } from "@/i18n";

type ModelSelectProps = {
  provider: string;
  baseUrl: string;
  apiKey?: string;
  value: string;
  onChange: (value: string) => void;
  embedOnly?: boolean;
  placeholder?: string;
};

export function ModelSelect({
  provider,
  baseUrl,
  apiKey,
  value,
  onChange,
  embedOnly = false,
  placeholder,
}: ModelSelectProps) {
  const { t } = useT();
  const [models, setModels] = useState<string[]>([]);
  const [loading, setLoading] = useState(false);
  const [manual, setManual] = useState(provider === "anthropic");
  const valueRef = useRef(value);
  valueRef.current = value;

  const fetchModels = async () => {
    if (provider === "anthropic") {
      setManual(true);
      return;
    }
    setLoading(true);
    try {
      const list = await invoke<string[]>("cmd_list_models", {
        provider,
        baseUrl: baseUrl.trim() || null,
        apiKey: apiKey?.trim() || null,
        embedOnly,
      });
      setModels(list);
      if (list.length === 0) {
        setManual(true);
      } else {
        setManual(false);
        if (!valueRef.current || !list.includes(valueRef.current)) {
          onChange(list[0]);
        }
      }
    } catch {
      setModels([]);
      setManual(true);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (provider === "anthropic") {
      setManual(true);
      return;
    }
    const timer = window.setTimeout(() => void fetchModels(), 400);
    return () => window.clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [provider, baseUrl, apiKey, embedOnly]);

  if (manual) {
    return (
      <div className="flex gap-2">
        <Input
          className="min-w-0 flex-1"
          value={value}
          onChange={(e) => onChange(e.target.value)}
          placeholder={placeholder}
        />
        {provider !== "anthropic" && (
          <Button
            type="button"
            variant="outline"
            size="icon"
            onClick={() => void fetchModels()}
            disabled={loading}
            title={t("settings.fetchModels")}
          >
            {loading ? <Loader2 className="h-4 w-4 animate-spin" /> : <RefreshCw className="h-4 w-4" />}
          </Button>
        )}
      </div>
    );
  }

  return (
    <div className="flex gap-2">
      <Select value={value} onValueChange={onChange}>
        <SelectTrigger className="min-w-0 flex-1">
          <SelectValue placeholder={loading ? t("settings.loadingModels") : t("settings.selectModel")} />
        </SelectTrigger>
        <SelectContent>
          {value && !models.includes(value) && <SelectItem value={value}>{value}</SelectItem>}
          {models.map((m) => (
            <SelectItem key={m} value={m}>
              {m}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      <Button
        type="button"
        variant="outline"
        size="icon"
        onClick={() => void fetchModels()}
        disabled={loading}
        title={t("settings.fetchModels")}
      >
        {loading ? <Loader2 className="h-4 w-4 animate-spin" /> : <RefreshCw className="h-4 w-4" />}
      </Button>
    </div>
  );
}
