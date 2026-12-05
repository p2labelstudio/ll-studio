# Native methods are looked up by name from liblabelcore.so.
-keep class com.lumevo.labelstudio.core.Core { native <methods>; }
# The engine calls back into Net by name for cloud sync.
-keep class com.lumevo.labelstudio.core.Net { public static <methods>; }
