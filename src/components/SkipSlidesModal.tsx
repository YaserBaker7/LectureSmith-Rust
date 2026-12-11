import { useEffect } from "react";
import { X, EyeOff, Check } from "lucide-react";
import type { SlideThumbnail } from "../types";
import { resolveImageSrc } from "../api";

interface SkipSlidesModalProps {
  isOpen: boolean;
  isLoading: boolean;
  thumbnails: SlideThumbnail[];
  skippedSlides: number[];
  onToggleSlide: (slideNum: number) => void;
  onClearAll: () => void;
  onClose: () => void;
}

export function SkipSlidesModal({
  isOpen,
  isLoading,
  thumbnails,
  skippedSlides,
  onToggleSlide,
  onClearAll,
  onClose,
}: SkipSlidesModalProps) {
  useEffect(() => {
    if (!isOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [isOpen, onClose]);

  if (!isOpen) return null;

  const skippedSet = new Set(skippedSlides);
  const sortedSkipped = [...skippedSlides].sort((a, b) => a - b);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center p-6 backdrop-blur-md"
      style={{ backgroundColor: "rgba(0, 0, 0, 0.56)" }}
      onClick={onClose}
    >
      <div
        className="w-full max-w-[900px] max-h-[82vh] rounded-2xl border flex flex-col overflow-hidden"
        style={{
          backgroundColor: "var(--bg-elevated)",
          borderColor: "var(--border-hairline)",
          boxShadow: "var(--shadow-popover)",
        }}
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div
          className="px-5 py-4 border-b flex items-center justify-between gap-4"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <div>
            <h2
              className="text-[15px] font-semibold tracking-tight"
              style={{ color: "var(--text-primary)" }}
            >
              Select slides to skip
            </h2>
            <p className="text-[12px] mt-0.5" style={{ color: "var(--text-muted)" }}>
              Skipped slides remain available as background context but won&apos;t receive full explanations.
            </p>
          </div>

          <button
            onClick={onClose}
            className="w-8 h-8 rounded-lg flex items-center justify-center transition-colors cursor-pointer"
            style={{ color: "var(--text-secondary)" }}
            onMouseEnter={(e) => (e.currentTarget.style.backgroundColor = "var(--bg-hover)")}
            onMouseLeave={(e) => (e.currentTarget.style.backgroundColor = "transparent")}
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Thumbnails Grid */}
        <div className="flex-1 overflow-y-auto p-5">
          {isLoading ? (
            <div className="grid grid-cols-3 gap-4">
              {Array.from({ length: 6 }).map((_, i) => (
                <div
                  key={i}
                  className="aspect-video rounded-xl animate-pulse-soft"
                  style={{ backgroundColor: "var(--bg-subtle)" }}
                />
              ))}
            </div>
          ) : (
            <div className="grid grid-cols-2 sm:grid-cols-3 gap-3.5">
              {thumbnails.map((thumb) => {
                const isSkipped = skippedSet.has(thumb.slideNumber);
                return (
                  <button
                    key={thumb.slideNumber}
                    onClick={() => onToggleSlide(thumb.slideNumber)}
                    className="group text-left rounded-xl p-2 border transition-all cursor-pointer"
                    style={{
                      backgroundColor: isSkipped ? "var(--accent-danger-bg)" : "var(--bg-subtle)",
                      borderColor: isSkipped ? "var(--accent-danger)" : "var(--border-hairline)",
                    }}
                  >
                    <div className="flex items-center justify-between mb-1.5 px-1">
                      <span
                        className="text-[12px] font-medium tabular-nums"
                        style={{ color: "var(--text-primary)" }}
                      >
                        Slide {thumb.slideNumber}
                      </span>
                      <span
                        className="text-[10.5px] font-medium px-1.5 py-0.5 rounded-md flex items-center gap-1"
                        style={{
                          backgroundColor: isSkipped ? "var(--accent-danger)" : "var(--bg-elevated)",
                          color: isSkipped ? "#ffffff" : "var(--text-muted)",
                        }}
                      >
                        {isSkipped ? (
                          <>
                            <EyeOff className="w-2.5 h-2.5" />
                            Skipped
                          </>
                        ) : (
                          <>
                            <Check className="w-2.5 h-2.5" />
                            Included
                          </>
                        )}
                      </span>
                    </div>

                    <div
                      className="relative aspect-video rounded-lg overflow-hidden border"
                      style={{
                        backgroundColor: "var(--bg-canvas)",
                        borderColor: "var(--border-subtle)",
                      }}
                    >
                      <img
                        src={resolveImageSrc(thumb.imagePath)}
                        alt={`Slide ${thumb.slideNumber}`}
                        className={`w-full h-full object-contain transition-all ${
                          isSkipped ? "opacity-30 grayscale" : "group-hover:scale-[1.02]"
                        }`}
                      />
                      {isSkipped && (
                        <div className="absolute inset-0 flex items-center justify-center">
                          <EyeOff className="w-7 h-7" style={{ color: "var(--accent-danger)" }} />
                        </div>
                      )}
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </div>

        {/* Footer */}
        <div
          className="px-5 py-3.5 border-t flex items-center justify-between gap-4"
          style={{
            backgroundColor: "var(--bg-subtle)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <div className="text-[12px] truncate" style={{ color: "var(--text-secondary)" }}>
            {sortedSkipped.length > 0 ? (
              <span>
                Skipping <strong style={{ color: "var(--text-primary)" }}>{sortedSkipped.length}</strong>{" "}
                slide{sortedSkipped.length === 1 ? "" : "s"}: {sortedSkipped.join(", ")}
              </span>
            ) : (
              <span style={{ color: "var(--text-muted)" }}>
                All {thumbnails.length} slides included
              </span>
            )}
          </div>

          <div className="flex items-center gap-2 shrink-0">
            {sortedSkipped.length > 0 && (
              <button
                onClick={onClearAll}
                className="h-8 px-3 rounded-lg text-[12px] font-medium border transition-colors cursor-pointer"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--border-hairline)",
                  color: "var(--text-secondary)",
                }}
              >
                Reset selection
              </button>
            )}
            <button
              onClick={onClose}
              className="h-8 px-4 rounded-lg text-[12.5px] font-medium transition-colors cursor-pointer"
              style={{
                backgroundColor: "var(--cta-bg)",
                color: "var(--cta-fg)",
              }}
            >
              Done
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
