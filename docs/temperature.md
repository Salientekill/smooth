# Temperature on the status bar

Enable or disable Temperature in Settings → Bar. Smooth first reads an optional
CPU temperature file, then reads the Windows Thermal Zone Information
performance counter, as Notivago does. If that counter cannot be opened,
Smooth tries WMI. The highest valid zone is shown with a `~` prefix after
the reading has changed by at least 0.5 °C. A thermal zone may refer to a
component other than the CPU.

Windows does not expose these readings on every computer. When no valid
reading is available, the bar shows `—°C`. Smooth does not install drivers or
request administrator access for temperature.

## Optional CPU sensor

An external sensor utility can write `cpu-temp.txt` in the Smooth data
directory, normally `%LOCALAPPDATA%\Smooth`. If `SMOOTH_HOME` is set, that
directory is used instead. Write the file atomically with two lines:

```text
cpu_temp=52.5
unix_ms=1798300000000
```

Use the actual current Unix timestamp in milliseconds. Smooth accepts readings
within five seconds of the current time and between 1 and 125 °C (exclusive).
The utility must keep updating the file. Sensor utilities and drivers are not
included.
