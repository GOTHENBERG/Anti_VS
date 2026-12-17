# Ассеты Anti_VS

Канонический каталог и формат каждого ресурса определяет [манифест](../data/assets_manifest.json). Изменяйте файл, который читает загрузчик, и проверяйте его потребителей по полю `consumers`. Поля `generators` и `origin` указывают источник воспроизводимых выходов и файлы без генератора. [Художественные ориентиры](../docs/ASSET_BIBLE.md)

[Театр затмения](../docs/THEATRE_OF_ECLIPSE.md) объединяет 54 игровых PNG. Для этих файлов используйте только `scripts/generate_eclipse.py`: прежние генераторы дают альтернативный рисунок даже при совпадении имени.

| Ресурсы | Что загружает игра | Где генерируется |
| --- | --- | --- |
| Кадры Босса | `sprites/knight_idle_0.png` … `knight_idle_3.png`, `knight_walk_0.png` … `knight_walk_3.png` | `generate_eclipse.py`. Варианты `generate_bosses.py` в `heroes/` хранятся для разработки. |
| Орда, легион, титаны | `sprites/`. Для скелета используется `mob_skeleton_white.png`, для гончей отдельные кадры. | `generate_eclipse.py`. Каталоги `monsters/` и `titans/` содержат авторские варианты. |
| Структуры, души, окружение | `sprites/` для алтаря, стены, обелиска и душ. `tiles/` для пола и кирпича. | `generate_eclipse.py`. Варианты для разработки находятся в `structures/` и `environment/`. |
| Снаряжение, VFX, UI | `icons/` для снаряжения, `sprites/` для эффектов и интерфейса. | `generate_eclipse.py` для `proj_*.png`. Для остальных: `generate_weapons.py`, `generate_missing_weapons.py`, `generate_evolutions.py`, `generate_passives.py`, `generate_vfx_ui.py`. |
| Музыка и эффекты | `audio/` для Ogg/WAV, `audio/playlist/` для девяти треков. Список воспроизведения задаёт код. `playlist.json` описывает композиции. | `generate_sfx.py` + FFmpeg/libvorbis: 20 оригинальных SFX (WAV/Ogg), только в staging. Музыка и резервные треки не генерируются. |
| Шрифты | `fonts/GameFont-Regular.ttf` и `fonts/GameFont-Bold.ttf` с резервными шрифтами. | Шрифты хранятся в репозитории. |

Игровые пиксельные спрайты и плитки используют `Nearest`. Иконки, шрифты и часть текстур эффектов используют `Linear`. Размеры файлов, кадры и фильтр указаны по каждому пути. При одинаковых именах у реликвии и эволюции верхний уровень `icons/` содержит вариант реликвии, а альтернативный рисунок находится в `icons/evolutions/`.

## Генерация и проверка

```powershell
python scripts/generate_eclipse.py
python scripts/generate_weapons.py --out-root C:/Temp/anti-vs-weapons
python scripts/validate_assets.py
```

По умолчанию каждый запуск пишет в новый каталог внутри `scratch/generated-assets/`. `--out-root` выбирает новый или пустой отдельный каталог. Результаты сохраняют структуру `assets/`. Для PNG нужен Pillow, для эксперимента `gen_flow.py` нужен NumPy и дополнительно Matplotlib при построении графика. Проверяйте результат до переноса выбранных файлов. После переноса обновите манифест командой `python scripts/validate_assets.py --write` и просмотрите diff.

В архив попадают строки с `ship: true`. Альтернативные рисунки и дубли остаются в дереве разработки. Ресурсы `include_bytes!` входят в исполняемый файл при компиляции. [Упаковщик](../scripts/package_release.py)
