with Ada.Containers.Vectors;
with Ada.Strings.Unbounded;
with Interfaces;

package LLVM_IR is
   type Return_Type is (I32, Void);

   type Function_Info is record
      Name           : Ada.Strings.Unbounded.Unbounded_String;
      Result_Type    : Return_Type;
      Has_Return_Value : Boolean := False;
      Return_Value   : Interfaces.Integer_32 := 0;
   end record;

   package Function_Vectors is new Ada.Containers.Vectors
     (Index_Type   => Positive,
      Element_Type => Function_Info);

   type Module_Info is record
      Functions : Function_Vectors.Vector;
   end record;

   Parse_Error : exception;

   function Parse_Module (Source : String) return Module_Info;
end LLVM_IR;
