# HPlus

HPlus tiene una ventana de interfaz para controlar una variedad de ajustes y personalizaciones. Puedes abrirla desde el icono de la barra del cliente o escribiendo `:hplus`.<br>
Esta extensión fue desarrollada con asistencia de IA, basándose en las ideas originales del proyecto HabboAirPlus.

## Comandos

### Ventana, páginas y apariencia del cliente

- `:hplus` — Abre la ventana de HPlus.
- `:looks` — Abre la ventana directamente en Vestuario.
- `:wincolor [color]` — Cambia el color de las ventanas; sin argumento, vuelve al color personalizado predeterminado.
- `:headercolor [color]` — Cambia el color del encabezado; sin argumento, vuelve al color personalizado predeterminado.
- `:barcolor [color]` — Cambia el color de la barra inferior; sin argumento, vuelve al color personalizado predeterminado.
- `:seasonal` — Activa o desactiva los colores de temporada.
- `:infostand` — Oculta o muestra el panel de información del cliente.
- `:fx [efecto]` — Muestra en tu avatar un efecto por nombre o número, solo para ti. Sin argumento, quita el efecto.
- `:handitem [objeto]` — Muestra en tu avatar un objeto en la mano por nombre o número, solo para ti. Sin argumento, quita el objeto.
- `:bcfloor` — Abre el editor del plano de la sala.
- `:safetybook` — Abre el libro de seguridad.
- `:habboway` — Abre las reglas de Habbo.
- `:calendar` — Abre el calendario.
- `:sit` — Fuerza a tu avatar a sentarse.
- `:stand` — Fuerza a tu avatar a ponerse de pie.

### Sala y furnis

- `:rr` — Sale de la sala actual y vuelve a entrar.
- `:roomlight [brillo]` — Cambia la iluminación de la sala; acepta un valor de 0 a 255. Sin argumento, restaura la iluminación original.
- `:bgcolor [color]` — Cambia el color de fondo de la sala. Sin argumento, restaura el fondo original.
- `:size [porcentaje]` — Fija el tamaño de vista de la sala; 100 es el tamaño normal y 200 el doble. Sin argumento, lo restaura.
- `:zoomf [porcentaje]` — Igual que `:size`: fija el tamaño de vista o lo restaura si se omite el porcentaje.
- `:rescam` — Vuelve a centrar la sala.
- `:rotate` — Reproduce el efecto de giro de la sala.
- `:changes` — Alterna entre conservar el suelo y las paredes tal como se ven y permitir que cambien normalmente.
- `:adblock` — Oculta o muestra los carteles publicitarios de la sala.
- `:spawn` — Pregunta el nombre de un furni y lo muestra en la sala solo para ti, en tu posición.
- `:cspawn` — Quita los furnis que hayas creado con `:spawn`.
- `:furnimark [objetivos]` — Marca furnis con un contorno y una etiqueta visibles para ti. Sin argumento, marca el furni seleccionado; también acepta uno o varios IDs o códigos técnicos. `all` marca todos los furnis del mismo código técnico que el seleccionado. Los códigos base también incluyen sus variantes de color, como `present_wrap*8` y `present_wrap*10`; si indicas una variante con `*n`, solo coincide ese color.
- `:fmclear` — Quita las marcas creadas con `:furnimark`.
- `:furnirem [objetivos]` — Oculta furnis solo para ti. Usa la misma selección y sintaxis de objetivos que `:furnimark`, incluido `all` y las variantes de color.
- `:frclear` — Vuelve a mostrar los furnis ocultados con `:furnirem`.
- `:totem` — Inicia o detiene el ciclo automático de usar, recoger y volver a colocar el totem seleccionado; cada paso ocurre cada 500 ms.
- `:mpu <URL>` — Añade un fondo personalizado en tu casilla actual de esta sala y la recarga. Puedes añadir varios; quedan configurados para esta sala hasta que cierres el cliente.
- `:mpuoffset <x> <y> <z>` — Cambia los desplazamientos de imagen del último fondo añadido manualmente en esta sala y la recarga.
- `:nompu` — Quita todos los fondos añadidos manualmente en esta sala y la recarga.
- `:mpupos <x> <y> <z>` — Cambia la posición del último fondo añadido manualmente en esta sala y la recarga.
- `:mpudebug` — Copia al portapapeles el URL completo, los desplazamientos y la posición de cada `ads_background` detectado, uno por línea.
- La opción Sala > Visualización `Mostrar furnis y MPUs spoofeados` controla los teleports falsos y fondos predefinidos de las dos salas compatibles del hotel español; viene activada.

### Acciones con clics y protecciones

- `:ctrl` — Activa o desactiva el uso de furnis con Ctrl y un clic.
- `:shift` — Activa o desactiva no caminar mientras mantienes Mayús.
- `:dc` — Activa o desactiva el uso de furnis con un clic.
- `:nodc` — Activa o desactiva la opción de no usar furnis con doble clic.
- `:playing` — Activa o desactiva la opción nativa del cliente para hacer clic a través de avatares.
- `:afk` — Activa o desactiva la actividad periódica cada 60 segundos mientras estás en una sala. Si no estás bailando, envía la expresión de avatar `0`; mientras bailas, intenta caminar una casilla más allá de las coordenadas máximas X e Y de la sala. Se detiene al salir de la sala. `:afkdebug` activa o desactiva avisos locales sobre esas acciones; está desactivado por defecto.
- `:walkblock` — Bloquea o permite caminar hasta que salgas de la sala.
- `:changes` — Mantiene el suelo y las paredes de la sala como están hasta que salgas.
- `:turnblock` — Bloquea o permite que tu avatar se gire para mirar al hacer clic.
- `:tradeblock` — Rechaza todos los intercambios o vuelve a permitirlos.
- `:wcublock` — Activa o desactiva el bloqueo de los clics wired a usuarios.
- Sala > En la sala `Bloquear clics wired si el user chooser está abierto pero el dueño de la sala lo deshabilitó` viene activado y respeta la restricción del dueño mientras el selector está abierto.
- `:clickuser [usuario]` — Hace clic en el usuario indicado o seleccionado aunque `:wcublock` esté activo o el dueño de la sala haya deshabilitado el user chooser.
- `:furni` — Fuerza la apertura del selector de furnis en la sala actual.
- `:chooser` — Fuerza la apertura del selector de usuarios en la sala actual.
- `:clickfurni [furni]` — Hace clic en un furni por nombre, código o ID; sin argumento, usa el seleccionado.
- `:usefurni [furni]` — Usa un furni por nombre, código o ID; sin argumento, usa el seleccionado.
- `:movetofurni [furni]` — Camina hasta un furni por nombre, código o ID; sin argumento, usa el seleccionado.

### Chat

- `:say <texto>` — Dice el texto tal cual, aunque parezca un comando.
- `:shout <texto>` — Grita el texto tal cual.
- `:whisper <texto>` — Susurra el texto al usuario seleccionado.
- `:chatmute` — Silencia o vuelve a escuchar el chat de la sala; los mensajes silenciados siguen en el historial.
- `:fmutepets` — Silencia o vuelve a escuchar a las mascotas.
- `:fmutebots` — Silencia o vuelve a escuchar a los bots.
- `:chatcolor` — Alterna entre leer todos los mensajes con el mismo color o conservar sus colores originales.
- `:typing` — Oculta o muestra a los demás que estás escribiendo.
- `:chatalarm [palabras]` — Configura las palabras que activan una alarma. Escríbelas entre corchetes, por ejemplo `:chatalarm [hola] [cobijita]`. Sin palabras, borra la lista.
- `:clearchat` — Limpia las burbujas de chat visibles en pantalla.
- `:clearhist` — Vacía el historial del chat.
- `:pingsay` — Dice en la sala el tiempo de respuesta del hotel. El color de la burbuja puede ser automático según el ping o usar el de tu avatar.
- `:flood <texto o comando>` — Repite cada segundo una frase en la sala o ejecuta repetidamente un comando. Sin texto, detiene la repetición.
- `:flooddelay <milisegundos>` — Cambia el intervalo de `:flood`; el mínimo es 100 ms. Si no escribes un valor, lo solicita.

### Avisos de llegada

- `:friendhl` — Oculta o vuelve a mostrar el nombre que el cliente coloca temporalmente sobre los amigos que entran a la sala.

### Vestuario e interacción con usuarios

- `:clone [usuario]` — Copia el look del usuario indicado o del seleccionado; las prendas que no tienes se omiten.
- `:saveclone [usuario]` — Guarda en tu vestuario el look del usuario indicado.
- `:savelook [nombre]` — Guarda tu look actual con el nombre indicado; si no escribes el nombre, lo solicita.
- `:uselook [nombre]` — Se pone un look guardado; si no escribes el nombre, lo solicita.
- `:removelook [nombre]` — Elimina un look guardado; si no escribes el nombre, lo solicita.
- `:clearlooks` — Elimina todos los looks guardados, previa confirmación.
- `:figure <look compartido>` — Se pone un look compartido pegando su texto después del comando.
- `:dance <número>` — Baila con el número indicado, del 1 al 4; `0` detiene el baile.
- `:respect [usuario]` — Da respeto al usuario indicado o al seleccionado.
- `:pass [usuario o mascota]` — Da el objeto que llevas en la mano al usuario indicado o seleccionado, o a la mascota indicada por su nombre.
- `:profile <ID de cuenta>` — Abre el perfil correspondiente al ID de cuenta.

### Atajos de teclado

- `:f1 <frase o comando>` — Asigna una frase o comando a F1; sin argumento, borra la asignación.
- `:f2 <frase o comando>` — Asigna una frase o comando a F2; sin argumento, borra la asignación.
- `:f3 <frase o comando>` — Asigna una frase o comando a F3; sin argumento, borra la asignación.
- `:f4 <frase o comando>` — Asigna una frase o comando a F4; sin argumento, borra la asignación.
- `:f5 <frase o comando>` — Asigna una frase o comando a F5; sin argumento, borra la asignación.
- `:f6 <frase o comando>` — Asigna una frase o comando a F6; sin argumento, borra la asignación.
- `:f7 <frase o comando>` — Asigna una frase o comando a F7; sin argumento, borra la asignación.
- `:f8 <frase o comando>` — Asigna una frase o comando a F8; sin argumento, borra la asignación.
- `:f9 <frase o comando>` — Asigna una frase o comando a F9; sin argumento, borra la asignación.
- `:f10 <frase o comando>` — Asigna una frase o comando a F10; sin argumento, borra la asignación.
- `:f11 <frase o comando>` — Asigna una frase o comando a F11; sin argumento, borra la asignación.
- `:f12 <frase o comando>` — Asigna una frase o comando a F12; sin argumento, borra la asignación.
- `:hkclear` — Desasigna todas las teclas, pero conserva las frases y comandos guardados en la interfaz.
- `:hkmode` — Alterna si los atajos se ejecutan al presionar la tecla o al soltarla.

### Navegador, información y misiones

- `:navfilter` — Activa o desactiva el filtro del navegador según las listas configuradas en la interfaz.
- `:showinfo` — Activa o desactiva mostrar IDs, posiciones, rotación y estado en la información de usuarios, mascotas y furnis.
- `:copyid` — Copia el ID del usuario o furni seleccionado.
- `:questsids` — Abre el visor de misiones con sus números.
- `:acceptquest <número>` — Inicia la misión indicada por su número.
- `:tplants` — Intenta curar las plantas monstruo vivas de la sala una por una, con un segundo entre intentos.
