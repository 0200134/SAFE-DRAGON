with Ada.Command_Line;
with Interfaces.C;

procedure Ada_Worker is
   function Verify_Stdin return Interfaces.C.int
     with Import, Convention => C, External_Name => "safe_dragon_verify_stdin";
   use type Interfaces.C.int;
   Result : constant Interfaces.C.int := Verify_Stdin;
begin
   if Result = 0 then
      Ada.Command_Line.Set_Exit_Status (Ada.Command_Line.Success);
   elsif Result = 1 then
      Ada.Command_Line.Set_Exit_Status (Ada.Command_Line.Failure);
   else
      Ada.Command_Line.Set_Exit_Status (2);
   end if;
end Ada_Worker;
