# libjpeg-turbo se enlaza estáticamente. Su runtime de C debe coincidir
# con el dinámico que usan Rust, Skia y Tesseract para Windows MSVC.
if(CMAKE_SOURCE_DIR MATCHES "/libjpeg-turbo$")
  set(WITH_CRT_DLL ON CACHE BOOL "Usar el runtime de C de Recrear" FORCE)
endif()
